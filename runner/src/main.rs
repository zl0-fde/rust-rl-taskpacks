use std::path::{Path, PathBuf};
use std::process::ExitCode;

use taskpack::{
    check_variant, default_work_base, export_for_solver, load_tasks, verify_task, Task, Variant,
};

const USAGE: &str = "\
taskpack: check verifiable coding tasks

USAGE:
  taskpack list
  taskpack verify [--all | <task-id>...] [--repeat N] [--keep] [--verbose]
  taskpack submit <task-id> <dir-with-src>
  taskpack export <task-id> <out-dir>

OPTIONS:
  --tasks <dir>   task folder (default: ./tasks)
  --work <dir>    where clean working copies are built (default: system temp)
";

struct Args {
    cmd: String,
    rest: Vec<String>,
    tasks: PathBuf,
    work: PathBuf,
    repeat: u32,
    keep: bool,
    verbose: bool,
    all: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().ok_or("missing command")?;
    let mut a = Args {
        cmd,
        rest: Vec::new(),
        tasks: PathBuf::from("tasks"),
        work: default_work_base(),
        repeat: 1,
        keep: false,
        verbose: false,
        all: false,
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--tasks" => a.tasks = it.next().ok_or("--tasks needs a value")?.into(),
            "--work" => a.work = it.next().ok_or("--work needs a value")?.into(),
            "--repeat" => {
                a.repeat = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| *n >= 1)
                    .ok_or("--repeat needs a number >= 1")?
            }
            "--keep" => a.keep = true,
            "--verbose" => a.verbose = true,
            "--all" => a.all = true,
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => a.rest.push(arg),
        }
    }
    Ok(a)
}

fn find<'a>(tasks: &'a [Task], id: &str) -> Result<&'a Task, String> {
    tasks
        .iter()
        .find(|t| t.meta.id == id)
        .ok_or_else(|| format!("no task with id {id}"))
}

fn run() -> Result<bool, String> {
    let args = parse_args().map_err(|e| {
        if e.is_empty() {
            USAGE.to_string()
        } else {
            format!("{e}\n\n{USAGE}")
        }
    })?;
    let tasks = load_tasks(&args.tasks).map_err(|e| e.to_string())?;
    match args.cmd.as_str() {
        "list" => {
            for t in &tasks {
                let flag = if t.meta.flags.is_empty() {
                    String::new()
                } else {
                    format!("  FLAGGED {:?}", t.meta.flags)
                };
                println!(
                    "{:<26} {:<12} {:<7} {}{}",
                    t.meta.id, t.meta.category, t.meta.difficulty, t.meta.summary, flag
                );
            }
            Ok(true)
        }
        "verify" => {
            let chosen: Vec<&Task> = if args.all || args.rest.is_empty() {
                tasks.iter().collect()
            } else {
                args.rest
                    .iter()
                    .map(|id| find(&tasks, id))
                    .collect::<Result<_, _>>()?
            };
            let mut all_ok = true;
            let mut checked = 0;
            for t in chosen {
                let report = verify_task(t, args.repeat, &args.work, args.keep)
                    .map_err(|e| e.to_string())?;
                println!("== {} ({})", t.meta.id, t.meta.category);
                for r in &report.results {
                    checked += 1;
                    let expect = match r.variant.expected() {
                        Some(taskpack::Expect::Pass) => "expect pass",
                        Some(taskpack::Expect::Fail) => "expect fail",
                        None => "",
                    };
                    let outs: Vec<String> = r.outcomes.iter().map(|o| o.to_string()).collect();
                    println!(
                        "   {:<4} {:<24} {:<12} got {:<28} {:>6.1}s",
                        if r.ok() { "ok" } else { "BAD" },
                        r.variant.label(),
                        expect,
                        outs.join(", "),
                        r.elapsed.as_secs_f64()
                    );
                    if args.verbose || !r.ok() {
                        for line in r
                            .last_output
                            .lines()
                            .filter(|l| !l.trim().is_empty())
                            .take(40)
                        {
                            println!("        | {line}");
                        }
                    }
                }
                if !report.flags.is_empty() {
                    println!("   FLAGGED, not shippable: {:?}", report.flags);
                }
                all_ok &= report.shippable();
            }
            println!(
                "{} variants checked, {} repeat(s) each: {}",
                checked,
                args.repeat,
                if all_ok {
                    "all as expected"
                } else {
                    "PROBLEMS FOUND"
                }
            );
            Ok(all_ok)
        }
        "submit" => {
            let [id, dir] = args.rest.as_slice() else {
                return Err(USAGE.to_string());
            };
            let t = find(&tasks, id)?;
            let v = Variant::Candidate(
                Path::new(dir)
                    .canonicalize()
                    .map_err(|e| format!("{dir}: {e}"))?,
            );
            let r = check_variant(t, &v, args.repeat, &args.work, args.keep)
                .map_err(|e| e.to_string())?;
            for line in r
                .last_output
                .lines()
                .filter(|l| !l.trim().is_empty())
                .take(60)
            {
                println!("| {line}");
            }
            let passed = r.outcomes.iter().all(|o| o.passed());
            println!(
                "{}: {}",
                t.meta.id,
                if passed { "ACCEPTED" } else { "REJECTED" }
            );
            Ok(passed)
        }
        "export" => {
            let [id, out] = args.rest.as_slice() else {
                return Err(USAGE.to_string());
            };
            let t = find(&tasks, id)?;
            export_for_solver(t, Path::new(out)).map_err(|e| e.to_string())?;
            println!(
                "exported {} (env + STATEMENT.md, no hidden tests) to {out}",
                t.meta.id
            );
            Ok(true)
        }
        other => Err(format!("unknown command {other}\n\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
