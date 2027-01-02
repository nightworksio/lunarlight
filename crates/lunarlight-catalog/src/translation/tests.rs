use super::*;

fn read(text: &str) -> Result<Translation, Error> {
    let file = File {
        name: "nl.toml",
        text,
    };
    Translation::read(file, Limits::new())
}

#[test]
fn a_translation_is_read_with_its_state_and_its_source() {
    let read = read(
        "[tag.long]\nmessage = \"te lang\"\nstate = \"draft\"\nsource = \"12\"\n\
         [closed]\nmessage = \"dicht\"\nstate = \"reviewed\"\nsource = \"34\"\n",
    )
    .unwrap();
    let messages: Vec<_> = read
        .messages()
        .iter()
        .map(|one| (one.id(), one.message(), one.state(), one.source()))
        .collect();
    assert_eq!(
        messages,
        [
            ("tag.long", "te lang", State::Draft, "12"),
            ("closed", "dicht", State::Reviewed, "34"),
        ]
    );
}

#[test]
fn a_translation_that_is_not_written_so_is_refused_at_its_line() {
    let refusals = [
        (
            "[a]\nmessage = \"m\"\nsource = \"1\"",
            "nl.toml:1: a.state: this key is needed and not there",
        ),
        (
            "[a]\nmessage = \"m\"\nstate = \"done\"\nsource = \"1\"",
            "nl.toml:3: a.state: the word is none of those its key takes",
        ),
        (
            "[a]\nmessage = \"m\"\nstate = \"draft\"",
            "nl.toml:1: a.source: this key is needed and not there",
        ),
        (
            "[a]\nmessage = \"m\"\nnote = \"n\"",
            "nl.toml:3: a.note: nothing reads this key here",
        ),
    ];
    for (text, said) in refusals {
        assert_eq!(read(text).unwrap_err().with_path().to_string(), said);
    }
}

#[test]
fn a_state_is_found_by_its_word() {
    assert_eq!(State::ALL.map(State::name), ["draft", "reviewed"]);
    assert_eq!(State::named("reviewed"), Some(State::Reviewed));
    assert_eq!(State::named("Draft"), None);
}
