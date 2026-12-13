use std::cell::Cell;
use std::rc::Rc;

use ttl_lru::{Clock, TtlLru};

struct ManualClock(Rc<Cell<u64>>);

impl Clock for ManualClock {
    fn now(&self) -> u64 {
        self.0.get()
    }
}

#[test]
fn entry_expires_after_ttl() {
    let t = Rc::new(Cell::new(1_000));
    let mut c = TtlLru::new(2, 10, ManualClock(t.clone()));
    c.put("a", 1);
    t.set(1_009);
    assert_eq!(c.get(&"a"), Some(&1));
    t.set(1_010);
    assert_eq!(c.get(&"a"), None);
    assert_eq!(c.len(), 0);
}
