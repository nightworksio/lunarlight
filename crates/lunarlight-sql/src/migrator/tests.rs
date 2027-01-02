use std::error::Error as _;

use lunarlight_store::MigrateError;

use super::*;

fn list() -> Migrations {
    Migrations::new(
        "app",
        [
            Migration::new(1, "notes", "CREATE TABLE notes (id INTEGER);").unwrap(),
            Migration::new(2, "tags", "CREATE TABLE tags (id INTEGER);").unwrap(),
            Migration::new(4, "links", "CREATE TABLE links (id INTEGER);").unwrap(),
        ],
    )
    .unwrap()
}

fn row(migrations: &Migrations, version: i64, state: &str) -> Recorded {
    let migration = migrations.get(version).unwrap();
    Recorded {
        version,
        name: migration.name().to_owned(),
        checksum: migration.checksum().to_owned(),
        state: state.to_owned(),
        ran_at: "2026-12-14 09:30:00".to_owned(),
    }
}

fn states(entries: &[Entry]) -> Vec<(i64, State)> {
    entries
        .iter()
        .map(|entry| (entry.version, entry.state))
        .collect()
}

#[test]
fn a_migration_that_ran_as_it_is_is_done_and_the_rest_pending() {
    let migrations = list();
    let entries = planned(&migrations, &[row(&migrations, 1, DONE)]).unwrap();
    assert_eq!(
        states(&entries),
        [(1, State::Done), (2, State::Pending), (4, State::Pending)]
    );
    assert_eq!(
        entries.first(),
        Some(&Entry {
            version: 1,
            name: "notes".to_owned(),
            state: State::Done,
            ran_at: Some("2026-12-14 09:30:00".to_owned()),
        })
    );
    assert_eq!(entries.get(1).and_then(|entry| entry.ran_at.clone()), None);
    assert!(entries.iter().all(|entry| refusal(entry, false).is_none()));
    let none = planned(&migrations, &[]).unwrap();
    assert_eq!(
        states(&none),
        [
            (1, State::Pending),
            (2, State::Pending),
            (4, State::Pending)
        ]
    );
}

#[test]
fn a_migration_changed_after_it_ran_is_told_by_its_text_or_its_name() {
    let migrations = list();
    let mut text = row(&migrations, 1, DONE);
    text.checksum = "0".repeat(64);
    let mut named = row(&migrations, 2, DONE);
    named.name = "labels".to_owned();
    let entries = planned(&migrations, &[text, named]).unwrap();
    assert_eq!(
        states(&entries),
        [
            (1, State::Changed),
            (2, State::Changed),
            (4, State::Pending)
        ]
    );
    // It is named as the program names it.
    assert_eq!(
        entries.get(1).map(|entry| entry.name.as_str()),
        Some("tags")
    );
    assert_eq!(
        entries.first().and_then(|entry| refusal(entry, true)),
        Some(MigrationError::Changed {
            version: 1,
            name: "notes".to_owned(),
            ran: Box::default(),
        })
    );
}

#[test]
fn a_migration_that_ran_and_is_not_listed_is_named_as_it_was_recorded() {
    let migrations = list();
    let unlisted = Recorded {
        version: 3,
        name: "gone".to_owned(),
        checksum: "0".to_owned(),
        state: DONE.to_owned(),
        ran_at: "then".to_owned(),
    };
    let entries = planned(&migrations, &[row(&migrations, 1, DONE), unlisted]).unwrap();
    assert_eq!(
        states(&entries),
        [
            (1, State::Done),
            (2, State::OutOfOrder),
            (3, State::Unlisted),
            (4, State::Pending)
        ]
    );
    assert_eq!(
        entries.iter().find_map(|entry| refusal(entry, false)),
        Some(MigrationError::OutOfOrder {
            version: 2,
            name: "tags".to_owned()
        })
    );
    // Told to run one out of order, a runner is still refused one that
    // ran and is not listed.
    assert_eq!(entries.get(1).and_then(|entry| refusal(entry, true)), None);
    assert_eq!(
        entries.iter().find_map(|entry| refusal(entry, true)),
        Some(MigrationError::Unlisted {
            version: 3,
            name: "gone".to_owned()
        })
    );
    assert_eq!(
        entries.get(2).and_then(|entry| refusal(entry, false)),
        Some(MigrationError::Unlisted {
            version: 3,
            name: "gone".to_owned()
        })
    );
}

#[test]
fn a_migration_begun_and_not_finished_is_unfinished_whatever_its_text() {
    let migrations = list();
    let mut begun = row(&migrations, 1, STARTED);
    begun.checksum = "changed".to_owned();
    let entries = planned(&migrations, &[begun]).unwrap();
    assert_eq!(
        states(&entries),
        [
            (1, State::Unfinished),
            (2, State::Pending),
            (4, State::Pending)
        ]
    );
    assert_eq!(
        entries.first().and_then(|entry| refusal(entry, true)),
        Some(MigrationError::Unfinished {
            version: 1,
            name: "notes".to_owned(),
            ran: Box::default(),
        })
    );
}

#[test]
fn a_failed_write_is_settled_by_what_the_record_holds() {
    let migrations = list();
    let notes = migrations.get(1).unwrap();
    let unfinished = Err(MigrationError::Unfinished {
        version: 1,
        name: "notes".to_owned(),
        ran: Box::default(),
    });
    assert_eq!(settled(&row(&migrations, 1, DONE), notes, true), Ok(true));
    assert_eq!(settled(&row(&migrations, 1, DONE), notes, false), Ok(false));
    for ours in [true, false] {
        assert_eq!(
            settled(&row(&migrations, 1, STARTED), notes, ours),
            unfinished
        );
    }
    let mut other = row(&migrations, 1, DONE);
    other.checksum = "another text".to_owned();
    assert_eq!(
        settled(&other, notes, true),
        Err(MigrationError::Changed {
            version: 1,
            name: "notes".to_owned(),
            ran: Box::default(),
        })
    );
    let mut renamed = row(&migrations, 1, DONE);
    renamed.name = "jottings".to_owned();
    assert!(matches!(
        settled(&renamed, notes, false),
        Err(MigrationError::Changed { .. })
    ));
    assert_eq!(
        settled(&row(&migrations, 1, "odd"), notes, true),
        Err(MigrationError::Foreign {
            ran: Box::default()
        })
    );
}

#[test]
fn a_row_in_another_state_records_no_migration() {
    let migrations = list();
    assert_eq!(
        planned(&migrations, &[row(&migrations, 1, "odd")]),
        Err(MigrationError::Foreign {
            ran: Box::default()
        })
    );
}

#[test]
fn each_state_has_its_name() {
    for (state, name) in [
        (State::Done, "done"),
        (State::Pending, "pending"),
        (State::Unfinished, "unfinished"),
        (State::Changed, "changed"),
        (State::Unlisted, "unlisted"),
        (State::OutOfOrder, "out_of_order"),
    ] {
        assert_eq!(state.name(), name);
    }
}

#[test]
fn each_repair_has_its_name() {
    assert_eq!(Repair::Undone.name(), "undone");
    assert_eq!(Repair::Done.name(), "done");
}

#[test]
fn what_a_run_answers_is_made_from_its_parts() {
    let applied = Applied::new(2, "tags");
    assert_eq!((applied.version, applied.name.as_str()), (2, "tags"));
    let migrated = Migrated::new(vec![applied.clone()], 3);
    assert_eq!((migrated.ran, migrated.lapses), (vec![applied], 3));
}

#[test]
fn the_checksum_is_recorded_as_sixty_four_digits() {
    let migration = Migration::new(1, "a", "").unwrap();
    assert_eq!(
        migration.checksum(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    // A record of the same text with its digits in upper case is another
    // text, and changed.
    let migrations = Migrations::new("app", [migration]).unwrap();
    let mut upper = row(&migrations, 1, DONE);
    upper.checksum = upper.checksum.to_uppercase();
    assert_eq!(
        states(&planned(&migrations, &[upper]).unwrap()),
        [(1, State::Changed)]
    );
}

#[test]
fn its_own_statements_are_written_in_the_dialect() {
    assert_eq!(
        own(
            Dialect::Sqlite,
            FORGET,
            vec!["app".into(), 1.into(), STARTED.into()]
        ),
        Statement::change(
            "DELETE FROM lunarlight_sql_migrations WHERE history = ?1 AND version = ?2 AND state = ?3",
            vec!["app".into(), 1.into(), STARTED.into()]
        )
    );
    assert_eq!(
        own(Dialect::Postgres, FORGET, vec![]),
        Statement::change(FORGET, vec![])
    );
}

#[test]
fn each_error_has_its_kind_and_says_what_went_wrong() {
    let (name, version) = ("notes".to_owned(), 3);
    for (error, kind, said) in [
        (
            MigrationError::Foreign { ran: Box::default() },
            "foreign",
            "the table lunarlight_sql_migrations holds a row that records no migration".to_owned(),
        ),
        (
            MigrationError::Busy {
                holder: Some("web-2".to_owned()),
            },
            "busy",
            "the lease on these migrations is held by web-2, and was not let go in the time given to wait".to_owned(),
        ),
        (
            MigrationError::Busy { holder: None },
            "busy",
            "the lease on these migrations was taken by another each time it was asked for, in the time given to wait".to_owned(),
        ),
        (
            MigrationError::LeaseForeign,
            "lease_foreign",
            "the lease's key holds something other than a lease".to_owned(),
        ),
        (
            MigrationError::LeaseLost { ran: Box::default() },
            "lease_lost",
            "the lease on these migrations was taken over while they ran; those that ran are recorded".to_owned(),
        ),
        (
            MigrationError::Changed {
                version,
                name: name.clone(),
                ran: Box::default(),
            },
            "changed",
            "migration 3, \"notes\", was changed after it ran; add a migration in place of changing one that ran".to_owned(),
        ),
        (
            MigrationError::Unlisted {
                version,
                name: name.clone(),
            },
            "unlisted",
            "migration 3, \"notes\", ran, and this program does not list it; run the program that does".to_owned(),
        ),
        (
            MigrationError::OutOfOrder {
                version,
                name: name.clone(),
            },
            "out_of_order",
            "migration 3, \"notes\", has not run, and one after it has; give it a version after the last that ran, or tell the runner to run migrations out of order".to_owned(),
        ),
        (
            MigrationError::Unfinished {
                version,
                name: name.clone(),
                ran: Box::default(),
            },
            "unfinished",
            "migration 3, \"notes\", was begun and is not recorded as done; another runner may still be running it, and where none is, look at what it left, and repair it as undone or done".to_owned(),
        ),
        (
            MigrationError::Moved {
                version,
                name: name.clone(),
                ran: Box::default(),
            },
            "moved",
            "migration 3, \"notes\", ran to its end while its record was let go of, as a repair does, so nothing records that it ran; take back what it changed before the migrations run again".to_owned(),
        ),
        (
            MigrationError::Control {
                version,
                name: name.clone(),
            },
            "control",
            "migration 3, \"notes\", begins or ends a transaction; each migration runs in the one its runner gives it".to_owned(),
        ),
        (
            MigrationError::Missing { version },
            "missing",
            "the list has no migration 3".to_owned(),
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        let id = lunarlight_said::Says::said(&error).id().to_owned();
        assert!(id.starts_with(&format!("sql.migration.{kind}")), "{id}");
        assert!(error.source().is_none(), "{kind}");
    }
}

#[test]
fn an_error_of_the_store_is_said_and_is_the_source() {
    let away = StoreError::unavailable("no answer in 5s");
    let (name, version) = ("notes".to_owned(), 3);
    for (error, kind, said) in [
        (
            MigrationError::Unreached {
                error: away.clone(),
                ran: Box::default(),
            },
            "unreached",
            format!(
                "the record of the migrations, or their lease, could not be read or written: {away}"
            ),
        ),
        (
            MigrationError::Failed {
                version,
                name: name.clone(),
                kept: Kept::Nothing,
                error: Box::new(away.clone()),
                ran: Box::default(),
            },
            "failed",
            format!("migration 3, \"notes\", failed, and nothing of it was kept: {away}"),
        ),
        (
            MigrationError::Failed {
                version,
                name: name.clone(),
                kept: Kept::Begun,
                error: Box::new(away.clone()),
                ran: Box::default(),
            },
            "failed",
            format!(
                "migration 3, \"notes\", failed, and what it changed before may be kept; it is recorded as begun: {away}"
            ),
        ),
        (
            MigrationError::Failed {
                version,
                name,
                kept: Kept::Unknown(Box::new(StoreError::refused("no such table"))),
                error: Box::new(away.clone()),
                ran: Box::default(),
            },
            "failed",
            format!(
                "migration 3, \"notes\", failed: {away}; whether it was kept is not known, as the record of the migrations could not be read after: {}",
                StoreError::refused("no such table")
            ),
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        let own = lunarlight_said::Says::said(&error).json();
        assert!(
            own.contains(r#""reason":{"id":"store.failed.unavailable""#),
            "{own}"
        );
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(away.to_string())
        );
    }
}

#[test]
fn a_layout_that_could_not_be_made_is_the_source() {
    let layout = MigrateError::Foreign;
    let error = MigrationError::Layout(layout.clone());
    assert_eq!(error.kind(), "layout");
    assert_eq!(
        error.to_string(),
        format!("the table lunarlight_sql_migrations could not be made: {layout}")
    );
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(layout.to_string())
    );
}

#[test]
fn each_kind_that_stops_a_run_midway_names_what_ran_before_it() {
    let before = vec![Applied {
        version: 1,
        name: "notes".to_owned(),
    }];
    let (name, version, ran): (_, _, Box<[Applied]>) = ("tags".to_owned(), 2, Box::default());
    let away = StoreError::unavailable("no answer in 5s");
    for error in [
        unreached(away.clone()),
        foreign(),
        MigrationError::LeaseLost {
            ran: Box::default(),
        },
        MigrationError::Changed {
            version,
            name: name.clone(),
            ran: ran.clone(),
        },
        MigrationError::Unfinished {
            version,
            name: name.clone(),
            ran: ran.clone(),
        },
        MigrationError::Moved {
            version,
            name: name.clone(),
            ran: ran.clone(),
        },
        MigrationError::Failed {
            version,
            name: name.clone(),
            kept: Kept::Nothing,
            error: Box::new(away),
            ran,
        },
    ] {
        assert_eq!(error.ran(), Vec::<Applied>::new(), "{error:?}");
        let kind = error.kind();
        let stopped = error.clone().after(before.clone());
        assert_eq!(stopped.ran(), before, "{kind}");
        assert_eq!(stopped.kind(), kind);
        // What it says is its own: the migrations it ran are its fields'.
        assert_eq!(stopped.to_string(), error.to_string());
    }
    // A kind that stops a run before its first migration ran none.
    for error in [
        MigrationError::Layout(MigrateError::Foreign),
        MigrationError::Busy { holder: None },
        MigrationError::LeaseForeign,
        MigrationError::Unlisted {
            version,
            name: name.clone(),
        },
        MigrationError::OutOfOrder {
            version,
            name: name.clone(),
        },
        MigrationError::Control { version, name },
        MigrationError::Missing { version },
    ] {
        assert_eq!(error.clone().after(before.clone()), error);
        assert_eq!(error.ran(), Vec::<Applied>::new());
    }
}
