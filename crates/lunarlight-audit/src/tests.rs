use std::time::Duration;

use lunarlight_said::Says as _;
use lunarlight_store::{Kv, Pair, Stamped, Versionstamp};
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};

use super::*;

/// What `future` answers, which a future of fakes does when it is first
/// polled.
fn ready<F: Future>(future: F) -> F::Output {
    answered(future).unwrap()
}

/// 2026-12-16T09:00:00Z, in nanoseconds since the Unix epoch.
const NOW: u64 = 1_797_411_600_000_000_000;

/// Six hundred years, past the last instant a key's twenty digits hold.
const PAST_THE_LAST: Duration = Duration::from_secs(19_000_000_000);

/// The clock the tests' entries are written at: [`NOW`].
fn clock() -> StoppedClock {
    StoppedClock::at("2026-12-16T09:00:00Z".parse().unwrap())
}

/// A log under `audit` in `kv`, at [`clock`], drawing its suffixes from
/// `random`, and the clock.
fn log(kv: &Arc<FakeKv>, random: FakeRandom) -> (Audit, StoppedClock) {
    let clock = clock();
    let audit = Audit::new("audit", Arc::clone(kv), clock.clone(), random);
    (audit, clock)
}

/// The pairs `kv` holds, by their keys.
fn held(kv: &FakeKv) -> Vec<(Vec<String>, String)> {
    let mut pairs = ready(kv.list(&[])).unwrap();
    pairs.sort_by(|one, other| one.key.cmp(&other.key));
    pairs
        .into_iter()
        .map(|pair| (pair.key, String::from_utf8(pair.value).unwrap()))
        .collect()
}

#[test]
fn an_entry_is_kept_under_its_instant_and_a_random_suffix_as_its_bytes() {
    let kv = Arc::new(FakeKv::default());
    let (audit, _) = log(&kv, FakeRandom::of([0xab, 1, 2, 3, 4, 5, 6, 0xef]));
    let entry = ready(audit.record("user:7", "note.delete", "note:\"12\"")).unwrap();
    assert_eq!(entry.actor().expose(), "user:7");
    assert_eq!(entry.action(), "note.delete");
    assert_eq!(entry.target().expose(), "note:\"12\"");
    assert_eq!(
        entry.at(),
        SystemTime::UNIX_EPOCH + Duration::from_nanos(NOW)
    );
    assert_eq!(
        held(&kv),
        [(
            vec![
                "audit".to_owned(),
                "01797411600000000000".to_owned(),
                "ab010203040506ef".to_owned()
            ],
            r#"{"actor":"user:7","action":"note.delete","target":"note:\"12\"","at":"01797411600000000000"}"#.to_owned()
        )]
    );
}

/// Whether `future` may be awaited by a handler, whose future each host
/// sends.
fn sendable<F: Future + Send>(future: F) -> F {
    future
}

#[test]
fn the_log_reads_back_in_the_order_it_was_written() {
    let kv = Arc::new(FakeKv::default());
    // The later entry draws the lesser suffix, so only its instant puts
    // it second.
    let (audit, clock) = log(&kv, FakeRandom::of([[9; SUFFIX], [1; SUFFIX]].concat()));
    ready(audit.record("user:7", "sign-in", "")).unwrap();
    clock.advance(Duration::from_nanos(1));
    ready(audit.record("user:7", "note.delete", "note:12")).unwrap();
    let entries = ready(sendable(audit.entries())).unwrap();
    let actions: Vec<&str> = entries.iter().map(Entry::action).collect();
    assert_eq!(actions, ["sign-in", "note.delete"]);
    assert_eq!(entries[0].target().expose(), "");
    assert!(entries[0].at() < entries[1].at());
}

#[test]
fn an_entry_prints_neither_its_actor_nor_its_target() {
    let kv = Arc::new(FakeKv::default());
    let (audit, _) = log(&kv, FakeRandom::seeded(1));
    let entry = ready(audit.record("token:hunter2", "key.revoke", "key:s3cr3t")).unwrap();
    let shown = format!("{entry:?} {} {}", entry.actor(), entry.target());
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(!shown.contains("s3cr3t"), "{shown}");
    assert!(shown.contains("key.revoke"), "{shown}");
    assert_eq!(format!("{audit:?}"), r#"Audit { prefix: "audit", .. }"#);
}

#[test]
fn a_field_past_its_bound_empty_or_of_a_control_character_is_refused_and_nothing_written() {
    let kv = Arc::new(FakeKv::default());
    let (audit, _) = log(&kv, FakeRandom::seeded(1));
    let refused = |actor: &str, action: &str, target: &str| {
        let error = ready(audit.record(actor, action, target)).unwrap_err();
        (error.kind(), error.field().map(Field::name))
    };
    let long = |field: Field| "x".repeat(field.most().saturating_add(1));
    assert_eq!(
        refused(&long(Field::Actor), "a", ""),
        ("too_long", Some("actor"))
    );
    assert_eq!(
        refused("u", &long(Field::Action), ""),
        ("too_long", Some("action"))
    );
    assert_eq!(
        refused("u", "a", &long(Field::Target)),
        ("too_long", Some("target"))
    );
    assert_eq!(refused("", "a", "t"), ("empty", Some("actor")));
    assert_eq!(refused("u", "", "t"), ("empty", Some("action")));
    assert_eq!(refused("u\n", "a", "t"), ("control", Some("actor")));
    assert_eq!(refused("u", "a\u{7f}", "t"), ("control", Some("action")));
    assert_eq!(refused("u", "a", "t\u{85}"), ("control", Some("target")));
    // Text that ends a line without a line feed, or reads in another order.
    for invisible in [
        '\u{2028}', '\u{2029}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}',
    ] {
        let target = format!("t{invisible}");
        assert_eq!(refused("u", "a", &target), ("control", Some("target")));
    }
    assert_eq!(held(&kv), []);
    // Each bound holds as many bytes as it says, in UTF-8.
    let most = "é".repeat(MOST_ACTOR / 2);
    assert!(ready(audit.record(&most, "a", "")).is_ok());
    let error = ready(audit.record(&format!("{most}x"), "a", "")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the audit entry's actor is longer than 256 bytes"
    );
}

#[test]
fn a_clock_before_the_epoch_or_random_bytes_not_drawn_write_nothing() {
    let kv = Arc::new(FakeKv::default());
    let (audit, clock) = log(&kv, FakeRandom::of([]));
    let error = ready(audit.record("u", "a", "t")).unwrap_err();
    assert_eq!(error.kind(), "undrawn");
    let fault = error.source().unwrap().to_string();
    assert_eq!(
        error.to_string(),
        format!("no random bytes were drawn for the audit entry's key: {fault}")
    );
    clock.set("1969-12-31T23:59:59Z".parse().unwrap());
    let error = ready(audit.record("u", "a", "t")).unwrap_err();
    assert_eq!((error.kind(), error.field()), ("clock", None));
    assert!(error.to_string().contains("before 1970"));
    assert_eq!(held(&kv), []);
}

#[test]
fn a_key_that_holds_an_entry_is_not_written_over() {
    let kv = Arc::new(FakeKv::default());
    let (audit, _) = log(&kv, FakeRandom::of([[3; SUFFIX], [3; SUFFIX]].concat()));
    ready(audit.record("user:7", "first", "")).unwrap();
    let error = ready(audit.record("user:8", "second", "")).unwrap_err();
    assert_eq!(error.kind(), "taken");
    let entries = ready(audit.entries()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].action(), "first");
}

#[test]
fn a_store_that_fails_is_its_error() {
    let kv = Arc::new(FakeKv::default());
    let (audit, _) = log(&kv, FakeRandom::seeded(1));
    kv.fail_next(StoreError::unavailable("the store is down"));
    let error = ready(audit.record("u", "a", "t")).unwrap_err();
    assert_eq!(error.kind(), "store");
    assert!(error.source().is_some());
    assert!(error.to_string().contains("the store is down"));
    kv.fail_next(StoreError::unavailable("the store is down"));
    assert_eq!(ready(audit.entries()).unwrap_err().kind(), "store");
    kv.fail_next(StoreError::unavailable("the store is down"));
    let forgotten = ready(audit.forget_before(SystemTime::UNIX_EPOCH + PAST_THE_LAST)).unwrap_err();
    assert_eq!(forgotten.kind(), "store");
}

/// Writes `value` at `key` of `kv`, below the prefix `audit`.
fn put(kv: &FakeKv, key: &[&str], value: &str) {
    let key: Vec<String> = std::iter::once("audit")
        .chain(key.iter().copied())
        .map(str::to_owned)
        .collect();
    ready(kv.set_if(&key, value.as_bytes().to_vec(), None)).unwrap();
}

#[test]
fn a_log_that_holds_what_it_does_not_write_is_not_read() {
    const AT: &str = "01797411600000000000";
    const SUFFIXED: &str = "0000000000000000";
    let unread = |key: &[&str], value: &str| {
        let kv = Arc::new(FakeKv::default());
        let (audit, _) = log(&kv, FakeRandom::seeded(1));
        put(&kv, key, value);
        ready(audit.entries()).unwrap_err().to_string()
    };
    let kept = r#"{"actor":"u","action":"a","target":"t","at":"01797411600000000000"}"#;
    // A key the log does not write.
    for key in [
        &["x"][..],
        &[AT, SUFFIXED, "more"],
        &["1797411600000000000", SUFFIXED],
        &["0179741160000000000x", SUFFIXED],
        &[AT, "00000000000000"],
        &[AT, "000000000000000G"],
        &[AT, "000000000000000A"],
    ] {
        assert!(
            unread(key, kept).contains("no entry it can read"),
            "{key:?}"
        );
    }
    assert_eq!(
        unread(&[AT, "000000000000000A"], kept),
        "the audit log holds no entry it can read at `01797411600000000000/000000000000000A`"
    );
    // A value that is no entry, or not as the log writes one.
    for value in [
        "",
        "\u{ff}",
        "[]",
        "{",
        r#"{"actor":"u","action":"a","target":"t","at":"01797411600000000001"}"#,
        r#"{"actor":"u","action":"a","target":"t","at":1797411600000000000}"#,
        r#"{"actor":"u","action":"a","target":"t"}"#,
        r#"{"actor":"","action":"a","target":"t","at":"01797411600000000000"}"#,
        r#"{"actor":"u","action":"a","target":7,"at":"01797411600000000000"}"#,
        r#"{"action":"a","actor":"u","target":"t","at":"01797411600000000000"}"#,
        r#"{"actor":"u","action":"a","target":"t","at":"01797411600000000000","more":1}"#,
        r#"{"actor":"u","actor":"u","action":"a","target":"t","at":"01797411600000000000"}"#,
        r#"{ "actor":"u","action":"a","target":"t","at":"01797411600000000000"}"#,
        // An escape that reads as the actor's own character.
        kept.replace(r#""u""#, r#""\u0075""#).as_str(),
    ] {
        assert!(
            unread(&[AT, SUFFIXED], value).contains("no entry it can read"),
            "{value}"
        );
    }
    // And one it does write is read.
    let kv = Arc::new(FakeKv::default());
    let (audit, _) = log(&kv, FakeRandom::seeded(1));
    put(&kv, &[AT, SUFFIXED], kept);
    assert_eq!(ready(audit.entries()).unwrap()[0].action(), "a");
}

#[test]
fn what_was_written_before_an_instant_is_forgotten() {
    let kv = Arc::new(FakeKv::default());
    let (audit, clock) = log(&kv, FakeRandom::seeded(1));
    ready(audit.record("u", "first", "")).unwrap();
    clock.advance(Duration::from_secs(1));
    let second = ready(audit.record("u", "second", "")).unwrap();
    clock.advance(Duration::from_secs(1));
    ready(audit.record("u", "third", "")).unwrap();
    let forgotten = |before: SystemTime| ready(audit.forget_before(before)).unwrap().forgotten();
    assert_eq!(
        forgotten(SystemTime::UNIX_EPOCH - Duration::from_secs(1)),
        0
    );
    assert_eq!(forgotten(second.at()), 1);
    let left: Vec<String> = ready(audit.entries())
        .unwrap()
        .iter()
        .map(|entry| entry.action().to_owned())
        .collect();
    assert_eq!(left, ["second", "third"]);
    assert_eq!(forgotten(SystemTime::UNIX_EPOCH + PAST_THE_LAST), 2);
    assert_eq!(ready(audit.entries()).unwrap(), []);
}

#[test]
fn a_key_the_log_does_not_write_is_passed_over_and_counted_and_the_rest_forgotten() {
    let kv = Arc::new(FakeKv::default());
    let (audit, clock) = log(&kv, FakeRandom::seeded(1));
    put(&kv, &["x"], "");
    ready(audit.record("u", "first", "")).unwrap();
    put(&kv, &["01797411600000000000", "000000000000000G"], "");
    clock.advance(Duration::from_secs(1));
    let second = ready(audit.record("u", "second", "")).unwrap();
    let done = ready(audit.forget_before(second.at())).unwrap();
    assert_eq!((done.forgotten(), done.unreadable()), (1, 2));
    assert_eq!(
        format!("{done:?}"),
        "Forgotten { forgotten: 1, unreadable: 2 }"
    );
    assert_eq!(
        held(&kv).len(),
        3,
        "both stray keys and the second are kept"
    );
    assert_eq!(Forgotten::default().forgotten(), 0);
}

#[test]
fn a_stretch_of_the_log_reads_the_entries_of_its_instants_alone() {
    let kv = Arc::new(FakeKv::default());
    let (audit, clock) = log(
        &kv,
        FakeRandom::of([[9; SUFFIX], [1; SUFFIX], [5; SUFFIX]].concat()),
    );
    let first = ready(audit.record("u", "first", "")).unwrap();
    clock.advance(Duration::from_secs(1));
    let second = ready(audit.record("u", "second", "")).unwrap();
    clock.advance(Duration::from_secs(1));
    let third = ready(audit.record("u", "third", "")).unwrap();
    let read = |from: SystemTime, to: SystemTime| -> Vec<String> {
        let entries = ready(sendable(audit.between(from, to))).unwrap();
        entries
            .iter()
            .map(|entry| entry.action().to_owned())
            .collect()
    };
    assert_eq!(read(first.at(), third.at()), ["first", "second"]);
    assert_eq!(read(second.at(), second.at()), Vec::<String>::new());
    assert_eq!(
        read(
            SystemTime::UNIX_EPOCH - Duration::from_secs(1),
            SystemTime::UNIX_EPOCH + PAST_THE_LAST
        ),
        ["first", "second", "third"]
    );
    assert_eq!(
        read(third.at(), SystemTime::UNIX_EPOCH + PAST_THE_LAST),
        ["third"]
    );
    // A value in the stretch that is no entry fails the read; one outside
    // it is not read.
    put(&kv, &["01797411601000000000", "0000000000000000"], "{}");
    assert_eq!(
        read(third.at(), SystemTime::UNIX_EPOCH + PAST_THE_LAST),
        ["third"]
    );
    let error = ready(audit.between(second.at(), third.at())).unwrap_err();
    assert_eq!(error.kind(), "unreadable");
    // So does a key whose instant nobody can tell.
    put(&kv, &["x"], "");
    let error =
        ready(audit.between(third.at(), SystemTime::UNIX_EPOCH + PAST_THE_LAST)).unwrap_err();
    assert_eq!(error.kind(), "unreadable");
    kv.fail_next(StoreError::unavailable("the store is down"));
    assert_eq!(
        ready(audit.between(first.at(), third.at()))
            .unwrap_err()
            .kind(),
        "store"
    );
}

/// A store whose every key is gone between the listing that names it and the
/// read of its value, as another instance forgets one.
struct Emptied(Arc<FakeKv>);

impl Kv for Emptied {
    fn get(
        &self,
        _: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        std::future::ready(Ok(None))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

#[test]
fn an_entry_another_forgot_since_the_keys_were_listed_is_no_longer_in_the_stretch() {
    let kv = Arc::new(FakeKv::default());
    let (kept, clock) = log(&kv, FakeRandom::of([9; SUFFIX]));
    let entry = ready(kept.record("u", "first", "")).unwrap();
    let to = entry.at() + Duration::from_secs(1);
    assert_eq!(ready(kept.between(entry.at(), to)).unwrap().len(), 1);
    let emptied = Audit::new("audit", Emptied(kv), clock, FakeRandom::of([]));
    assert_eq!(ready(emptied.between(entry.at(), to)).unwrap().len(), 0);
}

#[test]
fn each_field_names_itself_and_its_bound() {
    let named: Vec<(String, usize)> = [Field::Actor, Field::Action, Field::Target]
        .into_iter()
        .map(|field| (field.to_string(), field.most()))
        .collect();
    assert_eq!(
        named,
        [
            ("actor".to_owned(), 256),
            ("action".to_owned(), 64),
            ("target".to_owned(), 512)
        ]
    );
    assert_eq!(
        AuditError::Empty {
            field: Field::Action
        }
        .to_string(),
        "the audit entry's action is empty"
    );
    assert_eq!(
        AuditError::Control {
            field: Field::Target
        }
        .to_string(),
        "the audit entry's target holds a control or invisible character"
    );
    assert!(AuditError::Taken.source().is_none());
    assert_eq!(
        AuditError::Taken.to_string(),
        "the audit entry's key holds an entry already"
    );
}

#[test]
fn an_error_holds_a_fault_s_words_and_a_strange_key_apart() {
    let json = |error: &AuditError| error.said().json();
    let too_long = AuditError::TooLong {
        field: Field::Actor,
        most: 256,
    };
    assert_eq!(
        too_long.to_string(),
        "the audit entry's actor is longer than 256 bytes"
    );
    assert_eq!(
        json(&too_long),
        r#"{"id":"audit.field.too_long","arguments":{"field":"actor","most":256}}"#
    );
    assert_eq!(
        json(&AuditError::Clock),
        r#"{"id":"audit.clock","arguments":{}}"#
    );
    let down = AuditError::from(StoreError::unavailable("the store is down"));
    assert!(
        down.to_string()
            .starts_with("the audit log's store failed: ")
    );
    assert!(down.to_string().contains("the store is down"));
    assert!(json(&down).contains("audit.store"), "{}", json(&down));
    assert!(!json(&down).contains("is down"), "{}", json(&down));
    let undrawn = AuditError::Undrawn {
        fault: RandomError::unavailable("no entropy"),
    };
    assert!(
        undrawn
            .to_string()
            .starts_with("no random bytes were drawn for the audit entry's key: ")
    );
    assert!(json(&undrawn).contains("audit.undrawn"));
    assert!(!json(&undrawn).contains("no entropy"));
    // What another program wrote there is shown with nothing hidden in it.
    let strange = AuditError::Unreadable {
        entry: "a\u{1b}[2J".to_owned(),
    };
    assert_eq!(
        strange.to_string(),
        "the audit log holds no entry it can read at `a\\u{1b}[2J`"
    );
    assert!(!json(&strange).contains("[2J"));
}
