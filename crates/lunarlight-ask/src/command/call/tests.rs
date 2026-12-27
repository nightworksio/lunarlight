//! Calls read, and what is said of one that is none.

use super::*;

fn read(arguments: &[&str]) -> Result<Call, Problem> {
    let arguments: Vec<String> = arguments.iter().copied().map(str::to_owned).collect();
    Call::read(&arguments)
}

fn refused(arguments: &[&str]) -> String {
    let problem = read(arguments).unwrap_err();
    assert_eq!(problem.exit(), 2);
    problem.what().to_owned()
}

#[test]
fn options_are_read_anywhere_among_the_words() {
    let call = read(&[
        "oci",
        "manifest",
        "--inside",
        "a.example",
        "acme/app",
        "--platform",
        "linux/arm64",
        "--inside",
        "b.example",
        "--token-stdin",
    ])
    .unwrap();
    assert_eq!(
        call.ask(),
        Ask::Service(OfService::Image(OfImage::Manifest))
    );
    assert_eq!((call.word(0), call.word(1)), ("acme/app", ""));
    assert_eq!(call.one(PLATFORM), Some("linux/arm64"));
    assert_eq!(
        call.each(INSIDE).collect::<Vec<_>>(),
        ["a.example", "b.example"]
    );
    assert!(call.has(TOKEN_STDIN));
    assert!(!call.has(USER));
}

#[test]
fn a_word_may_start_with_dashes_after_two_of_their_own() {
    let call = read(&["version", "bump", "--scheme", "tag", "--", "--token"]).unwrap();
    assert_eq!(call.word(0), "--token");
    assert_eq!(call.one(SCHEME), Some("tag"));
    let call = read(&["version", "bump", "-"]).unwrap();
    assert_eq!(call.word(0), "-");
}

/// Nothing of what was given is said back: a credential put in the wrong
/// place would be in a job's log.
#[test]
fn what_is_wrong_with_a_call_is_said_without_what_was_given() {
    let credential = "A credential is never an argument, which every process here can read: name its variable with `--token-env`, or hand it over with `--token-stdin`.";
    let unknown =
        "An option is none of this command's. Its value is an argument of its own, after a space.";
    for (arguments, what) in [
        (&[][..], "There is no such question."),
        (&["secret"][..], "There is no such question."),
        (&["oci"][..], "There is no such question."),
        (
            &["ocu", "tags"][..],
            "There is no such question; `oci` is the nearest.",
        ),
        (
            &["oci", "tagz"][..],
            "There is no such question; `oci tags` is the nearest.",
        ),
        (&["oci", "secret-1"][..], "There is no such question."),
        (
            &["oci", "tags"][..],
            "`oci tags` takes another number of words than it was given, which is 1.",
        ),
        (
            &["oci", "tags", "acme/app", "secret-1"][..],
            "`oci tags` takes another number of words than it was given, which is 1.",
        ),
        (&["oci", "tags", "a", "--token", "secret-1"][..], credential),
        (&["oci", "tags", "a", "--token=secret-1"][..], credential),
        (
            &["oci", "tags", "a", "--password", "secret-1"][..],
            credential,
        ),
        (&["oci", "tags", "a", "--secret-1"][..], unknown),
        (
            &["oci", "tags", "a", "--mots", "5"][..],
            "An option is none of this command's; `--most` is the nearest.",
        ),
        (
            &["oci", "tags", "a", "--platform", "secret-1"][..],
            "`--platform` says nothing to `oci tags`.",
        ),
        (
            &["version", "read", "tag", "1", "--api", "secret-1"][..],
            "`--api` says nothing to `version read`.",
        ),
        (
            &["oci", "tags", "a", "--most"][..],
            "`--most` needs a value.",
        ),
        (
            &["oci", "tags", "a", "--user", ""][..],
            "`--user` needs a value.",
        ),
        (
            &["oci", "tags", "a", "--user", "--token-stdin"][..],
            "`--user` needs a value.",
        ),
        (
            &["oci", "tags", "a", "--most", "1", "--most", "2"][..],
            "`--most` is given twice.",
        ),
    ] {
        assert_eq!(refused(arguments), what, "{arguments:?}");
    }
}

#[test]
fn a_count_is_digits_from_one_to_the_most() {
    for (value, count) in [
        ("1", Some(1)),
        ("10", Some(10)),
        ("0", None),
        ("11", None),
        ("+1", None),
        ("x", None),
    ] {
        let call = read(&["oci", "tags", "a", "--most", value]).unwrap();
        assert_eq!(call.count(MOST, 10).ok(), count.map(Some), "{value}");
    }
    let call = read(&["oci", "tags", "a"]).unwrap();
    assert_eq!(call.count(MOST, 10), Ok(None));
}

/// The usage names each question with as many words as it takes and each
/// option, with a value where it takes one.
#[test]
fn the_usage_names_every_question_and_every_option() {
    for question in &QUESTIONS {
        let named = format!("  {} ", question.named());
        let line = USAGE.lines().find_map(|line| line.strip_prefix(&named));
        let words = line.unwrap().split(" [").next().unwrap();
        assert_eq!(words.split(' ').count(), question.words, "{named}");
        for option in question.options {
            assert!(
                OPTIONS.iter().any(|given| given.name == *option),
                "{option}"
            );
        }
    }
    for option in &OPTIONS {
        // A value is written a space after its option, and what an option
        // without one says stands further off, or a bracket closes it.
        let after = USAGE.split(option.name).nth(1).unwrap();
        let value = after
            .strip_prefix(' ')
            .is_some_and(|value| !value.starts_with(' '));
        assert_eq!(value, option.valued, "{}", option.name);
    }
}

#[test]
fn each_option_is_found_by_its_name_and_none_is_there_twice() {
    let made = [valued("--a"), repeated("--b"), flag("--c")];
    let made = made.map(|given| (given.name, given.valued, given.repeats));
    assert_eq!(
        made,
        [
            ("--a", true, false),
            ("--b", true, true),
            ("--c", false, false)
        ]
    );
    assert_eq!(options(), OPTIONS);
    for (at, given) in OPTIONS.iter().enumerate() {
        let first = OPTIONS.iter().position(|other| other.name == given.name);
        assert_eq!(first, Some(at), "{}", given.name);
        let taking = QUESTIONS.iter().find(|question| question.takes(given.name));
        assert_eq!(option(given.name, taking.unwrap()).unwrap(), given);
    }
    assert!(option("--none", &QUESTIONS[0]).is_err());
}

#[test]
fn each_question_is_found_by_its_names_and_none_is_there_twice() {
    let made = of_forge(OfForge::Tag, "tag", 3, &[JOB_TOKEN]);
    let ask = Ask::Service(OfService::Forge(OfForge::Tag));
    assert_eq!(made, question(ask, ["forge", "tag"], 3, &[JOB_TOKEN]));
    assert_eq!(
        (made.ask, made.words, made.options),
        (ask, 3, &[JOB_TOKEN][..])
    );
    assert_eq!(made.named(), "forge tag");
    assert_eq!(questions(), QUESTIONS);
    for (at, question) in QUESTIONS.iter().enumerate() {
        let first = QUESTIONS.iter().position(|other| other.ask == question.ask);
        assert_eq!(first, Some(at), "{}", question.named());
        let [engine, name] = [question.engine, question.name].map(str::to_owned);
        assert_eq!(asked(Some(&engine), Some(&name)).unwrap(), question);
    }
    let [engine, none] = ["oci", "none"].map(str::to_owned);
    assert!(asked(Some(&engine), Some(&none)).is_err());
    assert!(asked(None, None).is_err());
}
