use super::*;
use crate::testing::{a_credential, now};

/// The variable these tests name the secrets directory by, as an
/// application would name its own.
const SECRETS_DIR: &str = "MYAPP_SECRETS_DIR";

#[test]
fn debug_names_the_variables_and_shows_no_value() {
    let secrets = EnvSecrets::from_vars([("TOKEN".to_owned(), "hunter2".to_owned())]);
    assert_eq!(
        format!("{secrets:?}"),
        "EnvSecrets { names: [\"TOKEN\"], held: [], directory_variable: None, files: true }"
    );
    let named = secrets.with_directory_variable(SECRETS_DIR);
    assert_eq!(
        format!("{named:?}"),
        "EnvSecrets { names: [\"TOKEN\"], held: [], directory_variable: Some(\"MYAPP_SECRETS_DIR\"), files: true }"
    );
    let held = named.holding([("STORED".to_owned(), a_credential())]);
    let shown = format!("{held:?}");
    assert_eq!(
        shown,
        "EnvSecrets { names: [\"TOKEN\"], held: [\"STORED\"], directory_variable: Some(\"MYAPP_SECRETS_DIR\"), files: true }"
    );
    assert!(!shown.contains("hunter2") && !shown.contains(&a_credential()));
}

#[test]
fn a_secret_set_and_not_empty_is_read_and_any_other_is_missing() {
    let secrets = EnvSecrets::from_vars([
        ("TOKEN".to_owned(), "hunter2".to_owned()),
        ("EMPTY".to_owned(), String::new()),
    ]);
    let secret = now(secrets.get("TOKEN")).unwrap();
    assert_eq!(secret.expose(), "hunter2");
    assert_eq!(secret.name(), Some("TOKEN"));
    for name in ["EMPTY", "ABSENT"] {
        assert_eq!(
            now(secrets.get(name)).unwrap_err(),
            SecretError::Missing {
                name: name.to_owned()
            }
        );
    }
}

#[test]
fn no_environment_holds_no_secret() {
    assert_eq!(
        read(&EnvSecrets::default(), "TOKEN").unwrap_err(),
        SecretError::Missing {
            name: "TOKEN".to_owned()
        }
    );
    assert_eq!(
        format!("{:?}", EnvSecrets::default()),
        "EnvSecrets { names: [], held: [], directory_variable: None, files: true }"
    );
}

/// A path under this crate's `fixtures/`, where each file is a secret as an
/// operator might keep one. The tests read them and write nothing, so the
/// workspace's bans on writing files hold here too.
fn fixture(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(path)
        .display()
        .to_string()
}

fn vars(pairs: &[(&str, &str)]) -> EnvSecrets {
    EnvSecrets::from_vars(lunarlight_testkit::pairs(pairs)).with_directory_variable(SECRETS_DIR)
}

/// The same secrets as a target with no files reads them.
fn without_files(secrets: EnvSecrets) -> EnvSecrets {
    EnvSecrets {
        files: false,
        ..secrets
    }
}

fn read(secrets: &EnvSecrets, name: &str) -> Result<String, SecretError> {
    now(secrets.get(name)).map(|secret| secret.expose().to_owned())
}

fn missing(name: &str) -> SecretError {
    SecretError::Missing {
        name: name.to_owned(),
    }
}

#[test]
fn a_secret_is_read_from_the_file_its_file_variable_names_less_one_line_ending() {
    let lf = fixture("named/lf");
    let crlf = fixture("named/crlf");
    let two = fixture("named/two");
    let empty = fixture("named/empty");
    let secrets = vars(&[
        ("LF_FILE", &lf),
        ("CRLF_FILE", &crlf),
        ("TWO_FILE", &two),
        ("EMPTY_FILE", &empty),
        ("UNSET_FILE", ""),
    ]);
    assert_eq!(read(&secrets, "LF").unwrap(), "hunter2");
    assert_eq!(read(&secrets, "CRLF").unwrap(), "hunter2");
    assert_eq!(read(&secrets, "TWO").unwrap(), "hunter2\n");
    for name in ["EMPTY", "UNSET"] {
        assert_eq!(read(&secrets, name).unwrap_err(), missing(name));
    }
}

#[test]
fn one_line_ending_is_taken_and_nothing_else() {
    assert_eq!(line("hunter2"), "hunter2");
    assert_eq!(line("hunter2\n"), "hunter2");
    assert_eq!(line("hunter2\r\n"), "hunter2");
    assert_eq!(line("hunter2\r"), "hunter2\r");
    assert_eq!(line("hunter2\n\n"), "hunter2\n");
    assert_eq!(line("hunter2\r\n\r\n"), "hunter2\r\n");
    assert_eq!(line(" hunter2 \n"), " hunter2 ");
    assert_eq!(line("\n"), "");
    assert_eq!(line(""), "");
}

#[test]
fn a_secret_file_that_cannot_be_read_is_named_with_why() {
    let path = fixture("named/absent");
    let secrets = vars(&[("TOKEN_FILE", &path)]);
    assert_eq!(
        read(&secrets, "TOKEN").unwrap_err(),
        SecretError::unreadable("TOKEN", path, "entity not found")
    );
}

#[test]
fn a_secrets_directory_that_cannot_be_asked_makes_a_secret_unreadable_and_not_missing() {
    // One that is not there, as a mistyped one is, and one that is a file.
    for directory in [fixture("absent"), fixture("named/lf")] {
        let secrets = vars(&[(SECRETS_DIR, &directory), ("OTHER", "c")]);
        let path = format!("{directory}/TOKEN");
        let refused = read(&secrets, "TOKEN").unwrap_err();
        let reason = std::fs::read_to_string(&path).unwrap_err().kind();
        assert_eq!(refused, SecretError::unreadable("TOKEN", path, reason));
        // A secret given another way is read, as nothing is known to clash.
        assert_eq!(read(&secrets, "OTHER").unwrap(), "c");
        // A name no file of a directory has is looked for in none.
        assert_eq!(read(&secrets, "../TOKEN").unwrap_err(), missing("../TOKEN"));
    }
    // A directory that is there and holds no such file does not have it, nor
    // does one that holds a directory of that name.
    let held = fixture("outside/held");
    let secrets = vars(&[(SECRETS_DIR, &held)]);
    for name in ["TOKEN", "sub"] {
        assert_eq!(read(&secrets, name).unwrap_err(), missing(name));
    }
}

#[test]
fn a_secret_is_read_from_its_file_in_the_secrets_directory() {
    let held = fixture("held");
    let secrets = vars(&[(SECRETS_DIR, &held)]);
    assert_eq!(read(&secrets, "TOKEN").unwrap(), "hunter2");
    for name in [
        "ABSENT",
        "",
        ".",
        "..",
        "../TOKEN",
        "sub/TOKEN",
        "sub\\TOKEN",
    ] {
        assert_eq!(read(&secrets, name).unwrap_err(), missing(name), "{name}");
    }
}

#[test]
fn the_secrets_directory_is_named_by_the_variable_the_caller_chose_and_no_other() {
    let held = fixture("held");
    let pairs = [
        ("OTHER_SECRETS_DIR".to_owned(), held.clone()),
        ("LUNARLIGHT_SECRETS_DIR".to_owned(), held.clone()),
    ];
    // No variable was chosen, so no directory is looked in, whatever the
    // environment holds.
    let unnamed = EnvSecrets::from_vars(pairs.clone());
    assert_eq!(read(&unnamed, "TOKEN").unwrap_err(), missing("TOKEN"));
    // Another variable was chosen than the one that is set.
    let elsewhere = EnvSecrets::from_vars(pairs.clone()).with_directory_variable(SECRETS_DIR);
    assert_eq!(read(&elsewhere, "TOKEN").unwrap_err(), missing("TOKEN"));
    let chosen = EnvSecrets::from_vars(pairs).with_directory_variable("OTHER_SECRETS_DIR");
    assert_eq!(read(&chosen, "TOKEN").unwrap(), "hunter2");
    // The variable itself is an ordinary variable, read as any other.
    assert_eq!(read(&chosen, "OTHER_SECRETS_DIR").unwrap(), held);
    // Chosen and set to nothing is not set.
    let empty = vars(&[(SECRETS_DIR, "")]);
    assert_eq!(read(&empty, "TOKEN").unwrap_err(), missing("TOKEN"));
}

#[test]
fn a_secret_named_outside_the_secrets_directory_is_not_read() {
    // A `TOKEN` lies above the directory and another below it, and neither
    // is the directory's own.
    let held = fixture("outside/held");
    let secrets = vars(&[(SECRETS_DIR, &held)]);
    let above = vars(&[("ABOVE_FILE", &fixture("outside/TOKEN"))]);
    let below = vars(&[("BELOW_FILE", &fixture("outside/held/sub/TOKEN"))]);
    assert_eq!(read(&above, "ABOVE").unwrap(), "above");
    assert_eq!(read(&below, "BELOW").unwrap(), "below");
    for name in ["../TOKEN", "sub/TOKEN", "sub\\TOKEN"] {
        assert_eq!(read(&secrets, name).unwrap_err(), missing(name), "{name}");
    }
}

#[test]
fn a_name_is_a_file_of_the_directory_where_it_is_one_name_and_nothing_else() {
    for name in ["TOKEN", "app.token", "..token", "a b", "é"] {
        assert!(filed(name), "{name}");
    }
    for name in [
        "",
        ".",
        "..",
        "/",
        "/TOKEN",
        "TOKEN/",
        "TOKEN/.",
        "./TOKEN",
        "../TOKEN",
        "sub/TOKEN",
        "sub\\TOKEN",
        "C:TOKEN",
        "C:\\TOKEN",
        "TOKEN:stream",
    ] {
        assert!(!filed(name), "{name}");
    }
}

#[test]
fn a_secret_given_two_ways_is_refused() {
    let held = fixture("clash");
    let named = fixture("clash/named");
    let clashing = SecretError::Clashing {
        name: "TOKEN".to_owned(),
    };
    for pairs in [
        vec![("TOKEN", "c"), ("TOKEN_FILE", named.as_str())],
        vec![("TOKEN", "c"), (SECRETS_DIR, held.as_str())],
        vec![("TOKEN_FILE", named.as_str()), (SECRETS_DIR, held.as_str())],
        vec![
            ("TOKEN", "c"),
            ("TOKEN_FILE", named.as_str()),
            (SECRETS_DIR, held.as_str()),
        ],
    ] {
        assert_eq!(read(&vars(&pairs), "TOKEN").unwrap_err(), clashing);
    }
    let empty_beside_file = vars(&[("TOKEN", ""), ("TOKEN_FILE", named.as_str())]);
    assert_eq!(read(&empty_beside_file, "TOKEN").unwrap(), "b");
    // Each way alone is one way.
    assert_eq!(read(&vars(&[("TOKEN", "c")]), "TOKEN").unwrap(), "c");
    assert_eq!(read(&vars(&[(SECRETS_DIR, &held)]), "TOKEN").unwrap(), "a");
    // A directory that does not hold the secret is not a way it is given.
    let beside = vars(&[("OTHER", "c"), (SECRETS_DIR, held.as_str())]);
    assert_eq!(read(&beside, "OTHER").unwrap(), "c");
}

#[test]
fn where_there_are_no_files_a_variable_is_read_and_a_file_is_refused_with_why() {
    let held = fixture("clash");
    let named = fixture("clash/named");
    let no_files =
        |name: &str, path: String| SecretError::unreadable(name, path, "this target has no files");

    // A variable is read, and a secrets directory that cannot be asked what
    // it holds clashes with nothing.
    let given = without_files(vars(&[("TOKEN", "c"), (SECRETS_DIR, &held)]));
    assert_eq!(read(&given, "TOKEN").unwrap(), "c");

    // A file exists and is still not read: the answer is the target's, not
    // this machine's.
    let by_file = without_files(vars(&[("TOKEN_FILE", &named)]));
    assert_eq!(
        read(&by_file, "TOKEN").unwrap_err(),
        no_files("TOKEN", named.clone())
    );
    let by_directory = without_files(vars(&[(SECRETS_DIR, &held)]));
    assert_eq!(
        read(&by_directory, "TOKEN").unwrap_err(),
        no_files("TOKEN", fixture("clash/TOKEN"))
    );
    assert_eq!(
        read(&by_directory, "ABSENT").unwrap_err(),
        no_files("ABSENT", fixture("clash/ABSENT"))
    );
    // A name that is no file of the directory is missing, as everywhere.
    assert_eq!(
        read(&by_directory, "../TOKEN").unwrap_err(),
        missing("../TOKEN")
    );

    // What can be seen without files is still judged: a variable and its
    // file variable are two ways, and the file variable wins over the
    // directory as the place the error names.
    let both = without_files(vars(&[("TOKEN", "c"), ("TOKEN_FILE", &named)]));
    assert_eq!(
        read(&both, "TOKEN").unwrap_err(),
        SecretError::Clashing {
            name: "TOKEN".to_owned()
        }
    );
    let file_and_directory = without_files(vars(&[("TOKEN_FILE", &named), (SECRETS_DIR, &held)]));
    assert_eq!(
        read(&file_and_directory, "TOKEN").unwrap_err(),
        no_files("TOKEN", named)
    );
    assert_eq!(
        read(&without_files(vars(&[])), "TOKEN").unwrap_err(),
        missing("TOKEN")
    );
}

#[test]
fn this_target_has_files() {
    assert!(EnvSecrets::default().files);
}

#[test]
fn the_process_s_environment_is_read() {
    // Cargo sets this for every test it runs, to what it was when this was
    // compiled.
    let secrets = EnvSecrets::from_env();
    assert_eq!(
        read(&secrets, "CARGO_PKG_NAME").unwrap(),
        env!("CARGO_PKG_NAME")
    );
    assert_eq!(
        read(&secrets, "LUNARLIGHT_SECRET_NO_SUCH_VARIABLE").unwrap_err(),
        missing("LUNARLIGHT_SECRET_NO_SUCH_VARIABLE")
    );
}

#[test]
fn text_variables_are_kept_whole() {
    let kept: Vec<_> = texts([
        (OsString::from("TOKEN"), OsString::from("hunter2")),
        (OsString::from("EMPTY"), OsString::new()),
    ])
    .collect();
    assert_eq!(
        kept,
        [
            ("TOKEN".to_owned(), "hunter2".to_owned()),
            ("EMPTY".to_owned(), String::new()),
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_variable_that_is_not_text_is_left_out_and_the_rest_are_read() {
    use std::os::unix::ffi::OsStringExt;

    let not_text = || OsString::from_vec(vec![0x66, 0xff, 0x6f]);
    let kept: Vec<_> = texts([
        (OsString::from("BEFORE"), OsString::from("a")),
        (OsString::from("VALUE"), not_text()),
        (not_text(), OsString::from("name")),
        (OsString::from("AFTER"), OsString::from("b")),
    ])
    .collect();
    assert_eq!(
        kept,
        [
            ("BEFORE".to_owned(), "a".to_owned()),
            ("AFTER".to_owned(), "b".to_owned()),
        ]
    );
}

#[test]
fn a_secret_a_store_holds_is_read_and_one_it_holds_as_nothing_is_missing() {
    let secrets = vars(&[("TOKEN", "hunter2")]).holding(lunarlight_testkit::pairs(&[
        ("STORED", "hunter3"),
        ("BLANK", ""),
    ]));
    let secret = now(secrets.get("STORED")).unwrap();
    assert_eq!(secret.expose(), "hunter3");
    assert_eq!(secret.name(), Some("STORED"));
    assert_eq!(read(&secrets, "TOKEN").unwrap(), "hunter2");
    assert_eq!(read(&secrets, "BLANK").unwrap_err(), missing("BLANK"));
    assert_eq!(read(&secrets, "ABSENT").unwrap_err(), missing("ABSENT"));
}

#[test]
fn a_store_s_secret_also_given_another_way_is_refused() {
    let held = fixture("clash");
    let named = fixture("clash/named");
    let clashing = SecretError::Clashing {
        name: "TOKEN".to_owned(),
    };
    let store = lunarlight_testkit::pairs(&[("TOKEN", "d")]);
    for pairs in [
        vec![("TOKEN", "c")],
        vec![("TOKEN_FILE", named.as_str())],
        vec![(SECRETS_DIR, held.as_str())],
    ] {
        let secrets = vars(&pairs).holding(store.clone());
        assert_eq!(read(&secrets, "TOKEN").unwrap_err(), clashing, "{pairs:?}");
    }
    // A way that gives nothing is not a way it is given.
    let blank_beside_store = vars(&[("TOKEN", ""), ("TOKEN_FILE", "")]).holding(store.clone());
    assert_eq!(read(&blank_beside_store, "TOKEN").unwrap(), "d");
    let nothing_stored =
        vars(&[("TOKEN", "c")]).holding(lunarlight_testkit::pairs(&[("TOKEN", "")]));
    assert_eq!(read(&nothing_stored, "TOKEN").unwrap(), "c");
    // A directory that does not hold the secret is no clash for the store.
    let beside =
        vars(&[(SECRETS_DIR, held.as_str())]).holding(lunarlight_testkit::pairs(&[("OTHER", "d")]));
    assert_eq!(read(&beside, "OTHER").unwrap(), "d");
}

#[test]
fn what_a_store_holds_is_replaced_by_what_it_is_next_said_to_hold() {
    let secrets = vars(&[])
        .holding(lunarlight_testkit::pairs(&[("FIRST", "a")]))
        .holding(lunarlight_testkit::pairs(&[("SECOND", "b")]));
    assert_eq!(read(&secrets, "FIRST").unwrap_err(), missing("FIRST"));
    assert_eq!(read(&secrets, "SECOND").unwrap(), "b");
    // The rest of what it was made with stays.
    let directory =
        vars(&[(SECRETS_DIR, &fixture("held"))]).holding(lunarlight_testkit::pairs(&[]));
    assert_eq!(read(&directory, "TOKEN").unwrap(), "hunter2");
}

#[test]
fn where_there_are_no_files_a_store_s_secret_is_read_and_a_directory_clashes_with_nothing() {
    let held = fixture("clash");
    let named = fixture("clash/named");
    let secrets = without_files(vars(&[(SECRETS_DIR, &held)]))
        .holding(lunarlight_testkit::pairs(&[("TOKEN", "d")]));
    assert_eq!(read(&secrets, "TOKEN").unwrap(), "d");
    // A file variable beside it is still seen, and still two ways.
    let both = without_files(vars(&[("TOKEN_FILE", &named)]))
        .holding(lunarlight_testkit::pairs(&[("TOKEN", "d")]));
    assert_eq!(
        read(&both, "TOKEN").unwrap_err(),
        SecretError::Clashing {
            name: "TOKEN".to_owned()
        }
    );
}
