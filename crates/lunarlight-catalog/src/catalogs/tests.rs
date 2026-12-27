use std::time::Duration;

use lunarlight_said::{ByteSize, Decimal, Instant, Lasting, List, Name, Whole};

use super::*;
use crate::{FindingKind, Limits, source_of};

/// A catalog of `prefix` with one message `a`, in English and in each of
/// `others`: its tag, its state and its text.
fn catalog(prefix: &str, english: &str, arguments: &str, others: &[(&str, &str, &str)]) -> Catalog {
    let settings = format!("prefix = \"{prefix}\"");
    let text = format!("[a]\nnote = \"n\"\nmessage = '''{english}'''\n{arguments}\n");
    let source = source_of(english);
    let others: Vec<(String, String)> = others
        .iter()
        .map(|(tag, state, message)| {
            let text = format!(
                "[a]\nmessage = '''{message}'''\nstate = \"{state}\"\nsource = \"{source}\"\n"
            );
            (format!("{tag}.toml"), text)
        })
        .collect();
    let files = others.iter().map(|(name, text)| (name.as_str(), &**text));
    let own = [("catalog.toml", settings.as_str()), ("en.toml", &*text)];
    Catalog::read(own.into_iter().chain(files), Limits::new()).unwrap()
}

fn argument(name: &str, kind: &str) -> String {
    let holds = if matches!(kind, "text" | "list") {
        ", holds = \"name\""
    } else {
        ""
    };
    format!("arguments.{name} = {{ kind = \"{kind}\", shown = \"public\"{holds} }}")
}

/// What `said` is in the language `tag`, and which language that is.
fn shown(catalogs: &Catalogs, said: &Said<'_>, tag: &str) -> Option<(String, String)> {
    let rendered = catalogs.render(said, &tag.parse().unwrap())?;
    let language = rendered.language().as_str().to_owned();
    assert_eq!(rendered.text(), rendered.clone().into_text());
    Some((rendered.into_text(), language))
}

fn is(text: &str, language: &str) -> (String, String) {
    (text.to_owned(), language.to_owned())
}

#[test]
fn a_message_is_in_the_nearest_language_that_has_it() {
    let others = [
        ("nl", "reviewed", "gesloten"),
        ("pt-BR", "reviewed", "fechado"),
    ];
    let catalogs = Catalogs::new()
        .with(&catalog("acme", "closed", "", &others))
        .unwrap();
    let languages: Vec<&str> = catalogs.languages().iter().map(Tag::as_str).collect();
    assert_eq!(languages, ["en", "nl", "pt-BR"]);
    let said = Said::new("acme.a");
    for (asked, text, language) in [
        ("nl", "gesloten", "nl"),
        ("nl-BE", "gesloten", "nl"),
        ("NL", "gesloten", "nl"),
        ("pt-BR", "fechado", "pt-BR"),
        ("pt", "closed", "en"),
        ("ja", "closed", "en"),
        ("en-GB", "closed", "en"),
    ] {
        assert_eq!(
            shown(&catalogs, &said, asked),
            Some(is(text, language)),
            "{asked}"
        );
    }
    assert_eq!(shown(&catalogs, &Said::new("acme.b"), "nl"), None);
    assert_eq!(Catalogs::new().languages(), &[] as &[Tag]);
}

#[test]
fn a_draft_and_a_stale_translation_are_shown_where_that_is_asked() {
    let draft = catalog("acme", "closed", "", &[("nl", "draft", "gesloten")]);
    let old = "[a]\nmessage = \"dicht\"\nstate = \"reviewed\"\nsource = \"0\"\n";
    let files = [
        ("catalog.toml", "prefix = \"shop\""),
        ("en.toml", "[a]\nnote = \"n\"\nmessage = \"shut\"\n"),
        ("nl.toml", old),
    ];
    let stale = Catalog::read(files, Limits::new()).unwrap();
    let said = [Said::new("acme.a"), Said::new("shop.a")];
    let strict = Catalogs::new().with(&draft).unwrap().with(&stale).unwrap();
    let texts = said.clone().map(|said| shown(&strict, &said, "nl"));
    assert_eq!(texts, [Some(is("closed", "en")), Some(is("shut", "en"))]);
    assert_eq!(strict.languages().len(), 1);
    let all = Catalogs::new().drafts().with(&draft).unwrap();
    let all = all.with(&stale).unwrap();
    let texts = said.map(|said| shown(&all, &said, "nl"));
    assert_eq!(texts, [Some(is("gesloten", "nl")), Some(is("dicht", "nl"))]);
}

#[test]
fn a_later_catalog_words_a_message_anew() {
    let first = catalog("acme", "closed", "", &[("nl", "reviewed", "gesloten")]);
    let own = catalog("acme", "back soon", "", &[]);
    let catalogs = Catalogs::new().with(&first).unwrap().with(&own).unwrap();
    // The Dutch was made of the words that are gone.
    let said = Said::new("acme.a");
    assert_eq!(shown(&catalogs, &said, "nl"), Some(is("back soon", "en")));
}

#[test]
fn a_catalog_with_a_fault_is_refused() {
    let broken = catalog("acme", "{$x}", "", &[("nl", "draft", "{$x}")]);
    let found = Catalogs::new().with(&broken).unwrap_err();
    let kinds: Vec<FindingKind> = found.iter().map(Finding::kind).collect();
    assert_eq!(kinds, [FindingKind::UndeclaredArgument]);
}

#[test]
fn a_value_is_written_as_its_language_writes_it() {
    let files = ".input {$n :integer} .match $n one {{{$n} file}} * {{{$n} files}}";
    let dutch = ".input {$n :integer} .match $n one {{{$n} bestand}} * {{{$n} bestanden}}";
    let counted = catalog(
        "acme",
        files,
        &argument("n", "whole"),
        &[("nl", "reviewed", dutch)],
    );
    let catalogs = Catalogs::new().with(&counted).unwrap();
    let said = |n: u64| Said::new("acme.a").public("n", Whole::from(n));
    assert_eq!(
        shown(&catalogs, &said(1), "nl"),
        Some(is("1 bestand", "nl"))
    );
    assert_eq!(
        shown(&catalogs, &said(2), "nl"),
        Some(is("2 bestanden", "nl"))
    );
    assert_eq!(shown(&catalogs, &said(2), "en"), Some(is("2 files", "en")));
    let quoted = catalog(
        "acme",
        "{$t :lunarlight:quoted} is gone",
        &argument("t", "text"),
        &[("nl", "reviewed", "{$t :lunarlight:quoted} is weg")],
    );
    let catalogs = Catalogs::new().with(&quoted).unwrap();
    let said = Said::new("acme.a").public("t", "a\"\n");
    assert_eq!(
        shown(&catalogs, &said, "nl"),
        Some(is("\"a\\\"\\n\" is weg", "nl"))
    );
}

#[test]
fn a_name_a_decimal_and_an_instant_are_shown_as_they_are_written() {
    let decimal = Decimal::written("1.50").unwrap();
    let instant = Instant::written("2026-01-02T15:04:06Z").unwrap();
    for (kind, value, text) in [
        ("name", Argument::from(Name::of("stripe")), "na stripe"),
        ("decimal", Argument::from(decimal), "na 1.50"),
        (
            "instant",
            Argument::from(instant),
            "na 2026-01-02T15:04:06Z",
        ),
    ] {
        let others = [("nl", "reviewed", "na {$x}")];
        let one = catalog("acme", "after {$x}", &argument("x", kind), &others);
        let catalogs = Catalogs::new().with(&one).unwrap();
        let said = Said::new("acme.a").public("x", value);
        assert_eq!(shown(&catalogs, &said, "nl"), Some(is(text, "nl")));
    }
}

/// The units of a length of time and of a size are known in English alone.
#[test]
fn a_value_a_language_has_no_words_for_is_shown_in_english() {
    let others = [("nl", "reviewed", "na {$x}")];
    let lasting = Argument::from(Lasting::of(Duration::from_secs(2)));
    let size = Argument::from(ByteSize::of(1));
    for (kind, value, text) in [
        ("lasting", lasting, "after 2 seconds"),
        ("bytes", size, "after 1 byte"),
    ] {
        let one = catalog("acme", "after {$x}", &argument("x", kind), &others);
        let catalogs = Catalogs::new().with(&one).unwrap();
        let said = Said::new("acme.a").public("x", value);
        assert_eq!(shown(&catalogs, &said, "nl"), Some(is(text, "en")));
    }
    let one = catalog("acme", "after {$x}", &argument("x", "list"), &others);
    let catalogs = Catalogs::new().with(&one).unwrap();
    let said = Said::new("acme.a").public("x", List::of(&["a"]));
    assert_eq!(shown(&catalogs, &said, "nl"), Some(is("na a", "nl")));
}

#[test]
fn a_message_within_one_is_in_the_same_language_or_both_are_in_the_next() {
    let because = argument("b", "message");
    let outer = catalog(
        "acme",
        "not sent: {$b}",
        &because,
        &[("nl", "reviewed", "niet verstuurd: {$b}")],
    );
    let dutch = catalog("shop", "closed", "", &[("nl", "reviewed", "gesloten")]);
    let english = catalog("bank", "refused", "", &[]);
    let mut catalogs = Catalogs::new();
    for one in [&outer, &dutch, &english] {
        catalogs = catalogs.with(one).unwrap();
    }
    let said = |inner| Said::new("acme.a").public("b", Said::new(inner));
    assert_eq!(
        shown(&catalogs, &said("shop.a"), "nl"),
        Some(is("niet verstuurd: gesloten", "nl"))
    );
    assert_eq!(
        shown(&catalogs, &said("bank.a"), "nl"),
        Some(is("not sent: refused", "en"))
    );
    assert_eq!(shown(&catalogs, &said("gone.a"), "nl"), None);
}

#[test]
fn a_private_argument_is_written_unless_it_is_withheld() {
    let arguments = format!("{}\n{}", argument("n", "whole"), argument("p", "text"));
    let english =
        ".input {$n :integer} .match $n one {{one in {$p}}} * {{{$n} in {$p :lunarlight:quoted}}}";
    let one = catalog("acme", english, &arguments, &[]);
    let catalogs = Catalogs::new().with(&one).unwrap();
    let said = Said::new("acme.a")
        .private("n", Whole::from(2_u8))
        .private("p", "/run");
    assert_eq!(
        shown(&catalogs, &said, "en"),
        Some(is("2 in \"/run\"", "en"))
    );
    assert_eq!(
        shown(&catalogs, &said.shown(), "en"),
        Some(is("[withheld] in [withheld]", "en"))
    );
    // An argument that is missing is not one that is withheld.
    let said = Said::new("acme.a").private("p", "/run");
    assert_eq!(shown(&catalogs, &said, "en"), None);
    assert_eq!(shown(&catalogs, &said.shown(), "en"), None);
}

#[test]
fn a_value_keeps_its_place_in_a_line_read_from_the_right() {
    let others = [
        ("he", "reviewed", "נשלח {$x}"),
        ("nl", "reviewed", "verstuurd {$x}"),
    ];
    let one = catalog("acme", "sent {$x}", &argument("x", "text"), &others);
    let catalogs = Catalogs::new().with(&one).unwrap();
    let said = Said::new("acme.a").public("x", "a");
    assert_eq!(
        shown(&catalogs, &said, "he"),
        Some(is("נשלח \u{2068}a\u{2069}", "he"))
    );
    assert_eq!(shown(&catalogs, &said, "nl"), Some(is("verstuurd a", "nl")));
}

/// One message is in `nl-BE` and the other in `nl` alone: whoever tells both
/// tries each language with both.
#[test]
fn the_languages_near_a_reader_s_are_tried_one_by_one() {
    let near = [("nl-BE", "reviewed", "toe"), ("nl", "reviewed", "gesloten")];
    let catalogs = Catalogs::new()
        .with(&catalog("one", "closed", "", &near))
        .unwrap()
        .with(&catalog("two", "open", "", &[("nl", "reviewed", "open")]))
        .unwrap();
    let nearest = |tag: &str| -> Vec<String> {
        let near = catalogs.nearest(&tag.parse().unwrap());
        near.iter().map(ToString::to_string).collect()
    };
    assert_eq!(nearest("nl-BE"), ["nl-BE", "nl", "en"]);
    assert_eq!(nearest("nl"), ["nl", "en"]);
    assert_eq!(nearest("en"), ["en"]);
    assert_eq!(nearest("ja"), ["en"]);
    assert_eq!(
        Catalogs::new().nearest(&"nl".parse().unwrap()),
        Vec::<&Tag>::new()
    );
    let told = |id, tag: &str| catalogs.render_in(&Said::new(id), &tag.parse().unwrap());
    assert_eq!(told("one.a", "nl-BE").as_deref(), Some("toe"));
    assert_eq!(told("two.a", "nl-BE"), None);
    assert_eq!(told("two.a", "nl").as_deref(), Some("open"));
    assert_eq!(told("three.a", "nl"), None);
}
