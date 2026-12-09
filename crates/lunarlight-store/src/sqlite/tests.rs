use super::*;

#[test]
fn a_primary_or_extended_code_of_the_disk_or_a_lock_may_work_later() {
    for code in MAY_WORK_LATER {
        assert!(may_work_later(code.number), "{}", code.name);
        assert!(may_work_later_named(code.name), "{}", code.name);
        // An extended code is the primary one with more above its low byte.
        assert!(may_work_later(code.number | (1 << 8)), "{}", code.name);
        assert!(may_work_later_named(&format!("{}_READ", code.name)));
    }
    for number in [0, 1, 19, 26, 275, 2067] {
        assert!(!may_work_later(number), "{number}");
    }
    for name in [
        "SQLITE_ERROR",
        "SQLITE_CONSTRAINT",
        "SQLITE_NOTADB",
        "SQLITE_BUSYNESS",
        "SQLITE_BUS",
        "",
    ] {
        assert!(!may_work_later_named(name), "{name}");
    }
}

#[test]
fn only_the_constraints_of_the_table_are_about_the_table() {
    for code in OF_THE_TABLE {
        assert!(of_the_table(code.number), "{}", code.name);
        assert!(of_the_table_named(code.name), "{}", code.name);
        // Every one is an extended code of SQLITE_CONSTRAINT.
        assert_eq!(code.number & 0xff, 19, "{}", code.name);
    }
    // SQLITE_CONSTRAINT itself, and SQLITE_CONSTRAINT_TRIGGER.
    for number in [19, 1811] {
        assert!(!of_the_table(number), "{number}");
    }
    for name in [
        "SQLITE_CONSTRAINT",
        "SQLITE_CONSTRAINT_TRIGGER",
        "SQLITE_CONSTRAINT_UNIQUEX",
    ] {
        assert!(!of_the_table_named(name), "{name}");
    }
}
