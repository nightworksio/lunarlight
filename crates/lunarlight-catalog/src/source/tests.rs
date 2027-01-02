use super::*;
use crate::SOURCE;

fn read_text(text: &str) -> Result<Vec<Entry>, Error> {
    read(File { name: SOURCE, text }, Limits::new())
}

fn refused(text: &str) -> String {
    read_text(text).unwrap_err().with_path().to_string()
}

#[test]
fn a_message_is_read_with_its_note_and_its_arguments() {
    let entries = read_text(
        "[tag.long]\nnote = \"n\"\nmessage = \"over {$most}\"\n\
         arguments.most = { kind = \"whole\", shown = \"public\" }\n\
         arguments.tag = { kind = \"text\", shown = \"private\", holds = \"name\" }\n\
         [closed]\nnote = \"o\"\nmessage = \"m\"\n\
         [tag.short]\nnote = \"p\"\nmessage = \"q\"\n",
    )
    .unwrap();
    let ids: Vec<_> = entries.iter().map(Entry::id).collect();
    assert_eq!(ids, ["tag.long", "tag.short", "closed"]);
    assert_eq!(
        (entries[0].note(), entries[0].message()),
        ("n", "over {$most}")
    );
    let arguments: Vec<_> = entries[0]
        .arguments()
        .iter()
        .map(|declared| (declared.name(), declared.kind(), declared.marking()))
        .collect();
    assert_eq!(
        arguments,
        [
            ("most", ArgumentKind::Whole, Marking::Public),
            ("tag", ArgumentKind::Text, Marking::Private),
        ]
    );
    assert_eq!(entries[2].source(), source_of("m"));
}

/// `echo -n abc | sha256sum` begins with these.
#[test]
fn the_source_of_a_message_is_the_start_of_its_hash() {
    assert_eq!(source_of("abc"), "ba7816bf8f01cfea");
    assert_ne!(source_of("abc"), source_of("abd"));
}

#[test]
fn a_message_that_is_not_written_so_is_refused_at_its_line() {
    let refusals = [
        (
            "[a]\nmessage = \"m\"",
            "en.toml:1: a.note: this key is needed and not there",
        ),
        // With no `message` it is a group, which holds tables alone.
        (
            "[a]\nnote = {}",
            "en.toml:2: a.note: this is no name of a part of an id or of an argument",
        ),
        (
            "[a]\nnote = \"n\"",
            "en.toml:2: a.note: the value is of another type than its key takes",
        ),
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\nstate = \"draft\"",
            "en.toml:4: a.state: nothing reads this key here",
        ),
        (
            "[a.B]\nnote = \"n\"\nmessage = \"m\"",
            "en.toml:1: a.B: this is no name of a part of an id or of an argument",
        ),
        (
            "[a.bC]\nnote = \"n\"\nmessage = \"m\"",
            "en.toml:1: a.bC: this is no name of a part of an id or of an argument",
        ),
        (
            "[a.note]\nnote = \"n\"\nmessage = \"m\"",
            "en.toml:1: a.note: this is no name of a part of an id or of an argument",
        ),
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\narguments.B = { kind = \"text\", shown = \"public\", holds = \"name\" }",
            "en.toml:4: a.arguments.B: this is no name of a part of an id or of an argument",
        ),
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\narguments.b = { kind = \"txt\", shown = \"public\" }",
            "en.toml:4: a.arguments.b.kind: the word is none of those its key takes",
        ),
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\narguments.b = { kind = \"text\", shown = \"yes\" }",
            "en.toml:4: a.arguments.b.shown: the word is none of those its key takes",
        ),
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\narguments.b = { kind = \"text\", shown = \"public\", holds = \"mine\" }",
            "en.toml:4: a.arguments.b.holds: the word is none of those its key takes",
        ),
        // No argument is left unmarked.
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\narguments.b = { kind = \"text\" }",
            "en.toml:4: a.arguments.b.shown: this key is needed and not there",
        ),
        (
            "[a]\nnote = \"n\"\nmessage = \"m\"\narguments.b = { kind = \"text\", shown = \"public\", of = 1 }",
            "en.toml:4: a.arguments.b.of: nothing reads this key here",
        ),
    ];
    for (text, said) in refusals {
        assert_eq!(refused(text), said);
    }
}

/// A table with a `message` table in it is a group, whose part no id may be
/// named as.
#[test]
fn a_group_is_no_message() {
    assert_eq!(
        refused("[a.message.b]\nnote = \"n\"\nmessage = \"m\""),
        "en.toml:1: a.message: this is no name of a part of an id or of an argument"
    );
}

#[test]
fn an_id_is_held_to_its_length() {
    let text = |id: &str| format!("[{id}]\nnote = \"n\"\nmessage = \"m\"");
    let longest = "a".repeat(crate::MOST_ID_BYTES);
    assert_eq!(read_text(&text(&longest)).unwrap()[0].id(), longest);
    let longer = format!("{longest}a");
    assert_eq!(read_text(&text(&longer)).unwrap_err().kind(), "bad_name");
    // The parts of an id count together, with the `.` between them.
    let half = "a".repeat(64);
    let error = read_text(&text(&format!("{half}.{half}"))).unwrap_err();
    assert_eq!(error.reason(), ErrorKind::BadName);
}

#[test]
fn a_message_and_each_argument_may_say_the_most_characters_they_are() {
    let entries = read_text(
        "[snooze]\nnote = \"n\"\nmessage = \"Snooze {$lasts}\"\nmost = 75\n\
         arguments.lasts = { kind = \"lasting\", shown = \"public\", most = 20 }\n\
         [plain]\nnote = \"n\"\nmessage = \"{$n}\"\n\
         arguments.n = { kind = \"whole\", shown = \"public\" }\n\
         [runtime.most]\nnote = \"n\"\nmessage = \"m\"\n",
    )
    .unwrap();
    assert_eq!(entries[0].most(), Some(75));
    assert_eq!(entries[0].arguments()[0].most(), Some(20));
    assert_eq!(entries[1].most(), None);
    assert_eq!(entries[1].arguments()[0].most(), None);
    // A message may still be named `most`, as a part of its id.
    assert_eq!(entries[2].id(), "runtime.most");
}

#[test]
fn a_most_is_a_whole_number_of_one_or_more() {
    for most in ["0", "-1", "\"75\"", "1.5", "true"] {
        assert_eq!(
            refused(&format!(
                "[a]\nnote = \"n\"\nmessage = \"m\"\nmost = {most}"
            )),
            "en.toml:4: a.most: the value is of another type than its key takes",
            "{most}"
        );
        assert!(
            refused(&format!(
                "[a]\nnote = \"n\"\nmessage = \"{{$n}}\"\n\
                 arguments.n = {{ kind = \"whole\", shown = \"public\", most = {most} }}"
            ))
            .contains("the value is of another type than its key takes"),
            "{most}"
        );
    }
    let largest =
        read_text("[a]\nnote = \"n\"\nmessage = \"m\"\nmost = 9223372036854775807").unwrap();
    assert_eq!(largest[0].most(), Some(9_223_372_036_854_775_807));
    let one = read_text("[a]\nnote = \"n\"\nmessage = \"m\"\nmost = 1").unwrap();
    assert_eq!(one[0].most(), Some(1));
}
