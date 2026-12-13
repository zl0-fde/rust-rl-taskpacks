//! `taskpack`: load task packs, build each solution variant in a clean
//! directory, and check that the verifier separates right from wrong.
//!
//! A task pack lives in `tasks/<id>/`:
//!
//! ```text
//! task.toml        id, category, difficulty, summary, timeout_secs, flags
//! STATEMENT.md     what the solver is told
//! env/             the starting crate the solver sees (buggy or incomplete)
//! hidden/*.rs      verifier tests, copied into env/tests/ only at check time
//! reference/src/   reference solution (must pass)
//! alts/<name>/src/ other valid implementations (must pass)
//! wrong/<name>/src/ hard-coded, partial or subtly wrong solutions (must fail)
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Metadata from `task.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskMeta {
    pub id: String,
    pub category: String,
    pub difficulty: String,
    pub summary: String,
    pub timeout_secs: u64,
    /// Non-empty means the task was flagged (for example as ambiguous) and
    /// must not be shipped. `verify` reports flagged tasks as not shippable.
    pub flags: Vec<String>,
}

/// A task pack on disk.
#[derive(Debug, Clone)]
pub struct Task {
    pub dir: PathBuf,
    pub meta: TaskMeta,
}

/// Which source tree to drop into `src/` before running the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Variant {
    /// The untouched starting code from `env/src`.
    Original,
    Reference,
    Alt(String),
    Wrong(String),
    /// Any directory holding a `src/` tree or the source files themselves.
    Candidate(PathBuf),
}

impl Variant {
    /// What the verifier is supposed to say about this variant.
    /// `None` means "unknown" (a submitted candidate).
    pub fn expected(&self) -> Option<Expect> {
        match self {
            Variant::Original | Variant::Wrong(_) => Some(Expect::Fail),
            Variant::Reference | Variant::Alt(_) => Some(Expect::Pass),
            Variant::Candidate(_) => None,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Variant::Original => "original".into(),
            Variant::Reference => "reference".into(),
            Variant::Alt(n) => format!("alt/{n}"),
            Variant::Wrong(n) => format!("wrong/{n}"),
            Variant::Candidate(p) => format!("candidate:{}", p.display()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    Pass,
    Fail,
}

/// Result of one `cargo test` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    TestFail,
    CompileError,
    Timeout,
}

impl Outcome {
    pub fn passed(self) -> bool {
        self == Outcome::Pass
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Outcome::Pass => "pass",
            Outcome::TestFail => "tests failed",
            Outcome::CompileError => "compile error",
            Outcome::Timeout => "timeout",
        };
        f.write_str(s)
    }
}

#[derive(Debug)]
pub enum Error {
    Io(PathBuf, io::Error),
    Manifest(PathBuf, String),
    Layout(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
            Error::Manifest(p, m) => write!(f, "{}: {m}", p.display()),
            Error::Layout(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

fn io_err(p: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |e| Error::Io(p.to_path_buf(), e)
}

/// Parse the small subset of TOML used by `task.toml`:
/// `key = "string"`, `key = 123`, `key = ["a", "b"]`, comments and blank lines.
pub fn parse_manifest(text: &str, path: &Path) -> Result<TaskMeta, Error> {
    let bad = |m: String| Error::Manifest(path.to_path_buf(), m);
    let mut kv: BTreeMap<String, String> = BTreeMap::new();
    for (no, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| bad(format!("line {}: expected key = value", no + 1)))?;
        let k = k.trim().to_string();
        if kv.insert(k.clone(), v.trim().to_string()).is_some() {
            return Err(bad(format!("line {}: duplicate key {k}", no + 1)));
        }
    }
    let string = |k: &str| -> Result<String, Error> {
        let v = kv.get(k).ok_or_else(|| bad(format!("missing key {k}")))?;
        unquote(v).ok_or_else(|| bad(format!("{k}: expected a quoted string")))
    };
    let timeout_secs = match kv.get("timeout_secs") {
        None => 300,
        Some(v) => v
            .parse()
            .map_err(|_| bad("timeout_secs: expected an integer".into()))?,
    };
    let flags = match kv.get("flags") {
        None => Vec::new(),
        Some(v) => parse_string_array(v).ok_or_else(|| bad("flags: expected [\"...\"]".into()))?,
    };
    Ok(TaskMeta {
        id: string("id")?,
        category: string("category")?,
        difficulty: string("difficulty")?,
        summary: string("summary")?,
        timeout_secs,
        flags,
    })
}

fn unquote(v: &str) -> Option<String> {
    let inner = v.strip_prefix('"')?.strip_suffix('"')?;
    if inner.contains('"') {
        return None;
    }
    Some(inner.to_string())
}

fn parse_string_array(v: &str) -> Option<Vec<String>> {
    let inner = v.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(unquote)
        .collect()
}

impl Task {
    pub fn load(dir: &Path) -> Result<Task, Error> {
        let manifest = dir.join("task.toml");
        let text = fs::read_to_string(&manifest).map_err(io_err(&manifest))?;
        let meta = parse_manifest(&text, &manifest)?;
        let dir_name = dir.file_name().and_then(|s| s.to_str()).unwrap_or_default();
        if meta.id != dir_name {
            return Err(Error::Manifest(
                manifest,
                format!("id {:?} does not match folder name {:?}", meta.id, dir_name),
            ));
        }
        let task = Task {
            dir: dir.to_path_buf(),
            meta,
        };
        task.check_layout()?;
        Ok(task)
    }

    /// The pack must have every required part, and nothing from `hidden/`
    /// may leak into what the solver sees.
    pub fn check_layout(&self) -> Result<(), Error> {
        for part in [
            "STATEMENT.md",
            "env/Cargo.toml",
            "env/src",
            "hidden",
            "reference/src",
        ] {
            if !self.dir.join(part).exists() {
                return Err(Error::Layout(format!("{}: missing {part}", self.meta.id)));
            }
        }
        let hidden = self.hidden_tests()?;
        if hidden.is_empty() {
            return Err(Error::Layout(format!(
                "{}: hidden/ has no .rs files",
                self.meta.id
            )));
        }
        let env_tests = self.dir.join("env/tests");
        for h in &hidden {
            let name = h.file_name().unwrap_or_default();
            if env_tests.join(name).exists() {
                return Err(Error::Layout(format!(
                    "{}: hidden test {} is also in env/tests (leak)",
                    self.meta.id,
                    name.to_string_lossy()
                )));
            }
        }
        if self.wrong_names()?.is_empty() {
            return Err(Error::Layout(format!(
                "{}: needs at least one wrong/ solution to show the verifier rejects it",
                self.meta.id
            )));
        }
        Ok(())
    }

    pub fn hidden_tests(&self) -> Result<Vec<PathBuf>, Error> {
        let dir = self.dir.join("hidden");
        let mut out = Vec::new();
        for entry in fs::read_dir(&dir).map_err(io_err(&dir))? {
            let p = entry.map_err(io_err(&dir))?.path();
            if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
        out.sort();
        Ok(out)
    }

    fn sub_names(&self, sub: &str) -> Result<Vec<String>, Error> {
        let dir = self.dir.join(sub);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for entry in fs::read_dir(&dir).map_err(io_err(&dir))? {
            let entry = entry.map_err(io_err(&dir))?;
            if entry.path().join("src").is_dir() {
                out.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        out.sort();
        Ok(out)
    }

    pub fn alt_names(&self) -> Result<Vec<String>, Error> {
        self.sub_names("alts")
    }

    pub fn wrong_names(&self) -> Result<Vec<String>, Error> {
        self.sub_names("wrong")
    }

    /// Every variant with a known expected result, in a stable order.
    pub fn variants(&self) -> Result<Vec<Variant>, Error> {
        let mut v = vec![Variant::Original, Variant::Reference];
        v.extend(self.alt_names()?.into_iter().map(Variant::Alt));
        v.extend(self.wrong_names()?.into_iter().map(Variant::Wrong));
        Ok(v)
    }

    fn src_for(&self, variant: &Variant) -> PathBuf {
        match variant {
            Variant::Original => self.dir.join("env/src"),
            Variant::Reference => self.dir.join("reference/src"),
            Variant::Alt(n) => self.dir.join("alts").join(n).join("src"),
            Variant::Wrong(n) => self.dir.join("wrong").join(n).join("src"),
            Variant::Candidate(p) => {
                if p.join("src").is_dir() {
                    p.join("src")
                } else {
                    p.clone()
                }
            }
        }
    }
}

/// Load every task under `root` (a `tasks/` folder), sorted by id.
pub fn load_tasks(root: &Path) -> Result<Vec<Task>, Error> {
    let mut tasks = Vec::new();
    for entry in fs::read_dir(root).map_err(io_err(root))? {
        let p = entry.map_err(io_err(root))?.path();
        if p.join("task.toml").is_file() {
            tasks.push(Task::load(&p)?);
        }
    }
    tasks.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    Ok(tasks)
}

/// Copy a directory tree, skipping `target/` folders. Files are written
/// fresh (not `fs::copy`) so their modification time is "now" on every
/// platform and cargo never reuses a stale build.
pub fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    fs::create_dir_all(to).map_err(io_err(to))?;
    for entry in fs::read_dir(from).map_err(io_err(from))? {
        let entry = entry.map_err(io_err(from))?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        let ty = entry.file_type().map_err(io_err(&src))?;
        if ty.is_symlink() {
            return Err(Error::Layout(format!(
                "refusing to copy symlink {}",
                src.display()
            )));
        }
        if ty.is_dir() {
            if entry.file_name() == "target" {
                continue;
            }
            copy_tree(&src, &dst)?;
        } else {
            let bytes = fs::read(&src).map_err(io_err(&src))?;
            fs::write(&dst, bytes).map_err(io_err(&dst))?;
        }
    }
    Ok(())
}

/// Export what the solver is allowed to see: `env/` plus the statement.
pub fn export_for_solver(task: &Task, out: &Path) -> Result<(), Error> {
    if out.exists() {
        return Err(Error::Layout(format!("{} already exists", out.display())));
    }
    copy_tree(&task.dir.join("env"), out)?;
    let stmt = task.dir.join("STATEMENT.md");
    let bytes = fs::read(&stmt).map_err(io_err(&stmt))?;
    fs::write(out.join("STATEMENT.md"), bytes).map_err(io_err(out))?;
    Ok(())
}

/// Build a clean working copy: `env/`, then `src/` replaced by the variant,
/// then the hidden tests added to `tests/`.
pub fn prepare(task: &Task, variant: &Variant, work: &Path) -> Result<(), Error> {
    if work.exists() {
        fs::remove_dir_all(work).map_err(io_err(work))?;
    }
    copy_tree(&task.dir.join("env"), work)?;
    let src = task.src_for(variant);
    if !src.is_dir() {
        return Err(Error::Layout(format!(
            "{} has no source at {}",
            variant.label(),
            src.display()
        )));
    }
    let work_src = work.join("src");
    fs::remove_dir_all(&work_src).map_err(io_err(&work_src))?;
    copy_tree(&src, &work_src)?;
    let tests = work.join("tests");
    fs::create_dir_all(&tests).map_err(io_err(&tests))?;
    for h in task.hidden_tests()? {
        let bytes = fs::read(&h).map_err(io_err(&h))?;
        let dst = tests.join(h.file_name().unwrap_or_default());
        fs::write(&dst, bytes).map_err(io_err(&dst))?;
    }
    Ok(())
}

/// Run `cargo test --offline` in `dir`, killing it after `timeout`.
/// Returns the outcome and the combined output.
pub fn run_cargo_test(dir: &Path, timeout: Duration) -> Result<(Outcome, String), Error> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut child = Command::new(cargo)
        .args(["test", "--offline", "--quiet", "--color", "never"])
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .env_remove("RUSTFLAGS")
        .env("CARGO_TERM_COLOR", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(io_err(dir))?;

    // Drain both pipes on threads so a chatty build cannot block on a full pipe.
    let mut out = child.stdout.take().expect("piped stdout");
    let mut err = child.stderr.take().expect("piped stderr");
    let t_out = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let t_err = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });

    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(io_err(dir))? {
            break Some(status);
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let text = format!(
        "{}{}",
        t_out.join().unwrap_or_default(),
        t_err.join().unwrap_or_default()
    );
    let outcome = match status {
        None => Outcome::Timeout,
        Some(s) if s.success() => Outcome::Pass,
        Some(_) => classify_failure(&text),
    };
    Ok((outcome, text))
}

/// Tell a build failure apart from a failing test.
pub fn classify_failure(output: &str) -> Outcome {
    if output.contains("could not compile") || output.contains("error[E") {
        Outcome::CompileError
    } else {
        Outcome::TestFail
    }
}

/// One checked variant.
#[derive(Debug, Clone)]
pub struct VariantResult {
    pub variant: Variant,
    /// One outcome per repeat.
    pub outcomes: Vec<Outcome>,
    pub elapsed: Duration,
    /// Output of the last run, kept for diagnosis.
    pub last_output: String,
}

impl VariantResult {
    /// All repeats gave the same pass/fail answer.
    pub fn deterministic(&self) -> bool {
        self.outcomes
            .windows(2)
            .all(|w| w[0].passed() == w[1].passed())
    }

    /// Matches the expectation (and is deterministic).
    pub fn ok(&self) -> bool {
        let Some(expect) = self.variant.expected() else {
            return self.deterministic();
        };
        self.deterministic()
            && self.outcomes.iter().all(|o| match expect {
                Expect::Pass => o.passed(),
                Expect::Fail => !o.passed(),
            })
    }
}

#[derive(Debug, Clone)]
pub struct TaskReport {
    pub id: String,
    pub flags: Vec<String>,
    pub results: Vec<VariantResult>,
}

impl TaskReport {
    pub fn ok(&self) -> bool {
        self.results.iter().all(VariantResult::ok)
    }

    /// Verified and not flagged.
    pub fn shippable(&self) -> bool {
        self.ok() && self.flags.is_empty()
    }
}

static WORK_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A fresh, unique working directory under `base`.
pub fn fresh_work_dir(base: &Path, task_id: &str, label: &str) -> PathBuf {
    let n = WORK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let safe: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    base.join(format!("{task_id}-{safe}-{}-{n}", std::process::id()))
}

/// Check one variant `repeat` times, each in a new clean directory.
pub fn check_variant(
    task: &Task,
    variant: &Variant,
    repeat: u32,
    work_base: &Path,
    keep: bool,
) -> Result<VariantResult, Error> {
    let started = Instant::now();
    let mut outcomes = Vec::new();
    let mut last_output = String::new();
    for _ in 0..repeat.max(1) {
        let work = fresh_work_dir(work_base, &task.meta.id, &variant.label());
        prepare(task, variant, &work)?;
        let (outcome, out) = run_cargo_test(&work, Duration::from_secs(task.meta.timeout_secs))?;
        outcomes.push(outcome);
        last_output = out;
        if !keep {
            let _ = fs::remove_dir_all(&work);
        }
    }
    Ok(VariantResult {
        variant: variant.clone(),
        outcomes,
        elapsed: started.elapsed(),
        last_output,
    })
}

/// Check every known variant of a task.
pub fn verify_task(
    task: &Task,
    repeat: u32,
    work_base: &Path,
    keep: bool,
) -> Result<TaskReport, Error> {
    let mut results = Vec::new();
    for v in task.variants()? {
        results.push(check_variant(task, &v, repeat, work_base, keep)?);
    }
    Ok(TaskReport {
        id: task.meta.id.clone(),
        flags: task.meta.flags.clone(),
        results,
    })
}

/// Default place for working copies: outside the repository, so cargo
/// never sees the parent workspace.
pub fn default_work_base() -> PathBuf {
    std::env::temp_dir().join("taskpack-work")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> PathBuf {
        PathBuf::from("task.toml")
    }

    #[test]
    fn manifest_full() {
        let m = parse_manifest(
            "# c\nid = \"t1\"\ncategory = \"bug\"\ndifficulty = \"medium\"\nsummary = \"x = y\"\ntimeout_secs = 60\nflags = [\"ambiguous\", \"slow\"]\n",
            &p(),
        )
        .unwrap();
        assert_eq!(m.id, "t1");
        assert_eq!(m.summary, "x = y");
        assert_eq!(m.timeout_secs, 60);
        assert_eq!(m.flags, vec!["ambiguous", "slow"]);
    }

    #[test]
    fn manifest_defaults() {
        let m = parse_manifest(
            "id = \"a\"\ncategory = \"b\"\ndifficulty = \"c\"\nsummary = \"d\"\nflags = []\n",
            &p(),
        )
        .unwrap();
        assert_eq!(m.timeout_secs, 300);
        assert!(m.flags.is_empty());
    }

    #[test]
    fn manifest_errors() {
        assert!(
            parse_manifest("id = \"a\"\n", &p()).is_err(),
            "missing keys"
        );
        assert!(parse_manifest("id = a\n", &p()).is_err(), "unquoted");
        assert!(parse_manifest("nonsense\n", &p()).is_err(), "no equals");
        assert!(
            parse_manifest("id = \"a\"\nid = \"b\"\n", &p()).is_err(),
            "duplicate"
        );
        let bad_timeout = "id = \"a\"\ncategory = \"b\"\ndifficulty = \"c\"\nsummary = \"d\"\ntimeout_secs = soon\n";
        assert!(parse_manifest(bad_timeout, &p()).is_err());
    }

    #[test]
    fn expectations() {
        assert_eq!(Variant::Original.expected(), Some(Expect::Fail));
        assert_eq!(Variant::Wrong("x".into()).expected(), Some(Expect::Fail));
        assert_eq!(Variant::Reference.expected(), Some(Expect::Pass));
        assert_eq!(Variant::Alt("x".into()).expected(), Some(Expect::Pass));
        assert_eq!(Variant::Candidate("c".into()).expected(), None);
    }

    fn result(variant: Variant, outcomes: Vec<Outcome>) -> VariantResult {
        VariantResult {
            variant,
            outcomes,
            elapsed: Duration::ZERO,
            last_output: String::new(),
        }
    }

    #[test]
    fn result_ok_rules() {
        use Outcome::*;
        assert!(result(Variant::Reference, vec![Pass, Pass]).ok());
        assert!(
            !result(Variant::Reference, vec![Pass, TestFail]).ok(),
            "flaky"
        );
        assert!(result(Variant::Wrong("w".into()), vec![TestFail, CompileError]).ok());
        assert!(result(Variant::Original, vec![Timeout]).ok());
        assert!(
            !result(Variant::Wrong("w".into()), vec![Pass]).ok(),
            "verifier let it through"
        );
        assert!(
            !result(Variant::Alt("a".into()), vec![TestFail]).ok(),
            "verifier too strict"
        );
    }

    #[test]
    fn flagged_task_is_not_shippable() {
        let r = TaskReport {
            id: "t".into(),
            flags: vec!["ambiguous".into()],
            results: vec![result(Variant::Reference, vec![Outcome::Pass])],
        };
        assert!(r.ok());
        assert!(!r.shippable());
    }

    #[test]
    fn classify() {
        assert_eq!(
            classify_failure("error[E0308]: mismatched types"),
            Outcome::CompileError
        );
        assert_eq!(
            classify_failure("error: could not compile `x`"),
            Outcome::CompileError
        );
        assert_eq!(classify_failure("test foo ... FAILED"), Outcome::TestFail);
    }

    #[test]
    fn work_dirs_are_unique_and_safe() {
        let base = Path::new("base");
        let a = fresh_work_dir(base, "t1", "candidate:C:\\x y");
        let b = fresh_work_dir(base, "t1", "candidate:C:\\x y");
        assert_ne!(a, b);
        let name = a.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
            "{name}"
        );
    }

    #[test]
    fn copy_tree_skips_target() {
        let base = default_work_base().join(format!("unit-copy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        fs::create_dir_all(src.join("target/debug")).unwrap();
        fs::create_dir_all(src.join("a")).unwrap();
        fs::write(src.join("a/f.txt"), "hi").unwrap();
        fs::write(src.join("target/debug/big"), "x").unwrap();
        let dst = base.join("dst");
        copy_tree(&src, &dst).unwrap();
        assert_eq!(fs::read_to_string(dst.join("a/f.txt")).unwrap(), "hi");
        assert!(!dst.join("target").exists());
        fs::remove_dir_all(&base).unwrap();
    }
}
