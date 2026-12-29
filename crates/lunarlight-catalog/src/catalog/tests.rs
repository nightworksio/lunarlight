use super::*;
use crate::ArgumentKind;

const PREFIX: (&str, &str) = (SETTINGS, "prefix = \"acme\"\n");
const ONE: (&str, &str) = (SOURCE, "[closed]\nnote = \"n\"\nmessage = \"m\"\n");

fn refused(files: &[(&str, &str)]) -> String {
    let error = Catalog::read(files.iter().copied(), Limits::new()).unwrap_err();
    assert_eq!(error.kind(), error.reason().name());
    format!("{} {}", error.kind(), error.with_path())
}

#[test]
fn a_catalog_is_its_settings_its_english_and_each_translation() {
    let nl = "[closed]\nmessage = \"dicht\"\nstate = \"reviewed\"\nsource = \"0\"\n";
    let files = [("pt-BR.toml", ""), PREFIX, ("nl.toml", nl), ONE];
    let catalog = Catalog::read(files, Limits::new()).unwrap();
    assert_eq!(catalog.settings().prefix(), "acme");
    assert_eq!(catalog.messages().len(), 1);
    let languages: Vec<_> = catalog
        .translations()
        .iter()
        .map(|translation| (translation.language().as_str(), translation.file()))
        .collect();
    assert_eq!(
        languages,
        [
            ("pt-BR", "pt-BR.toml".to_owned()),
            ("nl", "nl.toml".to_owned())
        ]
    );
    assert_eq!(catalog.message("closed"), Some(&catalog.messages()[0]));
    assert_eq!(catalog.message("open"), None);
    assert_eq!(catalog.whole_id("closed"), "acme.closed");
}

#[test]
fn a_catalog_without_its_settings_or_its_english_is_refused() {
    assert_eq!(
        refused(&[ONE]),
        "no_file catalog.toml: the catalog has no such file"
    );
    assert_eq!(
        refused(&[PREFIX]),
        "no_file en.toml: the catalog has no such file"
    );
}

/// A second spelling of a language would be a second translation into it.
#[test]
fn a_file_named_after_no_language_is_refused() {
    for name in ["nl", "NL.toml", "nl_BE.toml", ".toml", "nl.json", "iw.toml"] {
        let said = refused(&[PREFIX, ONE, (name, "")]);
        assert_eq!(
            said,
            format!("bad_language {name}: it is named after no language as its tag is written")
        );
    }
}

#[test]
fn a_file_past_its_bounds_is_refused() {
    let read = |limits| Catalog::read([PREFIX, ONE], limits).map_err(|error| error.kind());
    let bytes = ONE.1.len();
    assert!(read(Limits::new().bytes(bytes).messages(1)).is_ok());
    assert_eq!(read(Limits::new().bytes(bytes - 1)), Err("too_large"));
    assert_eq!(read(Limits::new().messages(0)), Err("too_many_messages"));
}

#[test]
fn an_error_says_the_file_the_line_and_the_key() {
    let text = "[closed]\nnote = \"n\"\nmessage = \"m\"\nstat = 1\n";
    let error = Catalog::read([PREFIX, (SOURCE, text)], Limits::new()).unwrap_err();
    assert_eq!(error.reason(), ErrorKind::UnknownKey);
    assert_eq!(
        (error.file(), error.line(), error.path()),
        (
            SOURCE,
            Some(4),
            ["closed".to_owned(), "stat".to_owned()].as_slice()
        )
    );
    assert_eq!(error.to_string(), "en.toml:4: nothing reads this key here");
    assert_eq!(
        error.with_path().to_string(),
        "en.toml:4: closed.stat: nothing reads this key here"
    );
}

/// A float is no value a catalog has a key for, and no value the reader of
/// TOML answers.
#[test]
fn a_float_anywhere_is_of_the_wrong_type() {
    assert_eq!(
        refused(&[PREFIX, (SOURCE, "a = 1.5\n")]),
        "wrong_type en.toml:1: a: the value is of another type than its key takes"
    );
}

#[test]
fn every_kind_of_argument_is_found_by_its_word() {
    let words = ArgumentKind::ALL.map(ArgumentKind::name);
    assert_eq!(
        words,
        [
            "text", "phrase", "whole", "decimal", "instant", "lasting", "bytes", "list", "name",
            "message"
        ]
    );
    assert_eq!(words.map(ArgumentKind::named), ArgumentKind::ALL.map(Some));
}
