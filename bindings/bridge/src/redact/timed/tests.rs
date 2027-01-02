use super::*;
use crate::redact::{Learned, Told};
use crate::secret::Secret;

#[test]
fn a_clock_that_tells_none_lets_no_value_go() {
    let at = |milliseconds: i64| Instant::of(milliseconds).unwrap();
    let (none, some) = (Read(|| None), Read(move || Some(at(61_001))));
    assert_eq!(none.now(), Timestamp::MIN);
    assert_eq!(some.now(), at(61_001).timestamp());

    let told = Told::new();
    assert_eq!(told.now(), None);
    let learned = Learned::new("{}", 4, &[]).unwrap().told(&told).unwrap();
    told.set(Some(at(0)));
    assert_eq!(told.now(), Some(at(0)));
    learned
        .keep_until(&Secret::new(b"hunter2", None), at(60_000))
        .unwrap();
    told.set(None);
    assert_eq!(told.now(), None);
    let said = |learned: &Learned| learned.redactor().unwrap().text("hunter2 swordfish");
    assert!(said(&learned).contains("[REDACTED] swordfish"));
    // One sent while no time is told is held for as long as the process runs.
    let sent = r#"[{ "secret": 0 }]"#;
    learned
        .sent(sent, &[&Secret::new(b"swordfish", None)])
        .unwrap();
    told.set(Some(at(100_000_000_000_000)));
    assert!(said(&learned).contains("hunter2 [REDACTED]"));
}
