use super::*;

#[test]
fn the_checksum_is_fnv_1a_over_64_bits() {
    // The published values of FNV-1a over 64 bits.
    assert_eq!(checksum(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(checksum("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(checksum("foobar"), 0x8594_4171_f739_67e8);
    assert_ne!(checksum("CREATE TABLE a"), checksum("CREATE TABLE b"));
}

#[test]
fn a_line_end_is_one_however_it_is_written() {
    assert_eq!(checksum("a;\r\nb;\r\n"), checksum("a;\nb;\n"));
    // A carriage return alone is a character of the text.
    assert_ne!(checksum("a;\rb;"), checksum("a;b;"));
    assert_ne!(checksum("a\r"), checksum("a"));
    assert_ne!(checksum("a\r\r\n"), checksum("a\n"));
}

#[test]
fn a_migration_keeps_what_it_was_given() {
    let migration = Migration::new(3, "tags", "CREATE TABLE tags (id INTEGER);").unwrap();
    assert_eq!(migration.version(), 3);
    assert_eq!(migration.name(), "tags");
    assert_eq!(migration.text(), "CREATE TABLE tags (id INTEGER);");
    assert_eq!(
        migration.checksum(),
        checksum("CREATE TABLE tags (id INTEGER);")
    );
    assert_eq!(
        migration.statements(Dialect::Sqlite),
        ["CREATE TABLE tags (id INTEGER)"]
    );
}

#[test]
fn a_migration_shows_no_text() {
    let migration = Migration::new(1, "seed", "INSERT INTO keys VALUES ('tok-4f9a');").unwrap();
    let shown = format!("{migration:?}");
    assert!(!shown.contains("tok-4f9a"), "{shown}");
    assert_eq!(
        shown,
        format!(
            "Migration {{ version: 1, name: \"seed\", checksum: {:016x}, .. }}",
            migration.checksum()
        )
    );
}

#[test]
fn a_version_is_from_one_to_the_largest_exact_integer() {
    for version in [0, -1, 9_007_199_254_740_992, i64::MAX] {
        assert_eq!(
            Migration::new(version, "a", ""),
            Err(SetError::Version { version })
        );
    }
    assert!(Migration::new(1, "a", "").is_ok());
    assert!(Migration::new(EXACT_INTEGER, "a", "").is_ok());
}

#[test]
fn a_file_is_read_for_its_version_and_its_name() {
    let migration = Migration::from_file("0042_add_tags.sql", "SELECT 1;").unwrap();
    assert_eq!(migration.version(), 42);
    assert_eq!(migration.name(), "add_tags");
    assert_eq!(migration.text(), "SELECT 1;");
    let dated = Migration::from_file("20261214093000_notes.sql", "").unwrap();
    assert_eq!(dated.version(), 20_261_214_093_000);
}

#[test]
fn a_file_named_otherwise_is_refused() {
    for file in [
        "notes.sql",
        "0001_notes.txt",
        "0001_notes",
        "0001_.sql",
        "_notes.sql",
        "v1_notes.sql",
        "1a_notes.sql",
        "-1_notes.sql",
    ] {
        assert_eq!(
            Migration::from_file(file, ""),
            Err(SetError::File {
                file: file.to_owned()
            }),
            "{file}"
        );
    }
    assert_eq!(
        Migration::from_file("0000_notes.sql", ""),
        Err(SetError::Version { version: 0 })
    );
    assert_eq!(
        Migration::from_file("99999999999999999999_notes.sql", ""),
        Err(SetError::Version { version: i64::MAX })
    );
}

#[test]
fn a_list_is_in_the_order_of_its_versions() {
    let list = Migrations::new(
        "app",
        [
            Migration::new(10, "c", "").unwrap(),
            Migration::new(2, "a", "").unwrap(),
            Migration::new(3, "b", "").unwrap(),
        ],
    )
    .unwrap();
    assert_eq!(list.history(), "app");
    let versions: Vec<i64> = list.list().iter().map(Migration::version).collect();
    assert_eq!(versions, [2, 3, 10]);
    assert_eq!(list.get(3).map(Migration::name), Some("b"));
    assert_eq!(list.get(10).map(Migration::name), Some("c"));
    assert_eq!(list.get(4), None);
}

#[test]
fn two_migrations_of_one_version_are_refused() {
    let refused = Migrations::new(
        "app",
        [
            Migration::new(1, "a", "").unwrap(),
            Migration::new(2, "b", "").unwrap(),
            Migration::new(2, "c", "").unwrap(),
        ],
    );
    assert_eq!(refused, Err(SetError::Twice { version: 2 }));
    assert!(Migrations::new("app", []).unwrap().list().is_empty());
}

#[test]
fn a_list_is_read_from_files() {
    let list = Migrations::from_files(
        "app",
        [("0002_tags.sql", "B;"), ("0001_notes.sql", "A;")],
    )
    .unwrap();
    let names: Vec<&str> = list.list().iter().map(Migration::name).collect();
    assert_eq!(names, ["notes", "tags"]);
    assert_eq!(
        Migrations::from_files("app", [("0001_notes.sql", ""), ("notes.sql", "")]),
        Err(SetError::File {
            file: "notes.sql".to_owned()
        })
    );
}

#[test]
fn each_error_has_its_kind_and_says_what_went_wrong() {
    for (error, kind, said) in [
        (
            SetError::Version { version: 0 },
            "version",
            "a migration's version is from 1 to 9007199254740991, and 0 is not",
        ),
        (
            SetError::Twice { version: 2 },
            "twice",
            "two migrations have the version 2",
        ),
        (
            SetError::File {
                file: "notes.sql".to_owned(),
            },
            "file",
            "the file notes.sql is not named for a version and a name, as 0001_notes.sql is",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
    }
}
