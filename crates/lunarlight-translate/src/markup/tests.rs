use std::collections::BTreeSet;

use lunarlight_said::Says as _;

use super::*;

fn kept() -> Text {
    Text::new()
        .translate("Hi <")
        .keep("{a}")
        .translate(" & ")
        .keep("<b>")
}

#[test]
fn every_reason_has_its_name_and_a_sentence_of_its_own() {
    let mut sentences = BTreeSet::new();
    for lost in MarkupError::ALL {
        assert!(sentences.insert(lost.to_string()));
        assert_eq!(lost.said().id(), format!("translate.lost.{}", lost.kind()));
    }
    let names: Vec<_> = MarkupError::ALL.iter().map(|lost| lost.kind()).collect();
    assert_eq!(names, ["dropped", "repeated", "markup"]);
}

#[test]
fn a_text_that_keeps_nothing_is_sent_as_it_is() {
    assert_eq!(write(&kept(), Service::DeepL, false), "Hi <{a} & <b>");
    assert_eq!(
        read("Hallo <b>", &kept(), Service::DeepL, false),
        Ok("Hallo <b>".to_owned())
    );
}

#[test]
fn each_service_keeps_a_part_in_its_own_element() {
    assert_eq!(
        write(&kept(), Service::DeepL, true),
        "Hi &lt;<x id=\"0\">{a}</x> &amp; <x id=\"1\">&lt;b&gt;</x>"
    );
    assert_eq!(
        write(&kept(), Service::Azure, true),
        "Hi &lt;<span class=\"notranslate\" id=\"0\">{a}</span> &amp; <span class=\"notranslate\" id=\"1\">&lt;b&gt;</span>"
    );
    for service in [Service::Google, Service::GoogleBasic] {
        assert_eq!(
            write(&Text::new().keep("k"), service, true),
            "<span translate=\"no\" id=\"0\">k</span>"
        );
    }
    assert_eq!(
        write(&kept(), Service::LibreTranslate, true),
        "Hi &lt;<span translate=\"no\" id=\"0\"></span> &amp; <span translate=\"no\" id=\"1\"></span>"
    );
}

#[test]
fn a_kept_part_is_read_back_as_the_caller_wrote_it() {
    let answer = "<x id=\"1\">B</x> und &lt;<x id='0'/>&#65;&#x42;&quot;&apos;&gt;&nbsp;";
    assert_eq!(
        read(answer, &kept(), Service::DeepL, true),
        Ok("<b> und <{a}AB\"'>\u{a0}".to_owned())
    );
    let spaced = "<x\tid=\"0\" a='b'>x</x><x  id = \"1\" >y</x>";
    assert_eq!(
        read(spaced, &kept(), Service::DeepL, true),
        Err(MarkupError::Markup)
    );
    let attributed = "<x lang=\"de\" id = '0'>x</x><x id=\"1\" />";
    assert_eq!(
        read(attributed, &kept(), Service::DeepL, true),
        Ok("{a}<b>".to_owned())
    );
}

#[test]
fn a_part_dropped_or_written_twice_is_lost() {
    assert_eq!(
        read("<x id=\"0\"></x>", &kept(), Service::DeepL, true),
        Err(MarkupError::Dropped)
    );
    assert_eq!(
        read(
            "<x id=\"0\"></x><x id=\"0\"></x><x id=\"1\"></x>",
            &kept(),
            Service::DeepL,
            true
        ),
        Err(MarkupError::Repeated)
    );
}

#[test]
fn markup_that_was_not_sent_is_lost() {
    for answer in [
        "<b>",
        "<x id=\"2\"></x>",
        "<x id=\"\"></x>",
        "<x id=\"a\"></x>",
        "<x></x>",
        "<x id></x>",
        "<x id=0></x>",
        "<x id=\"0></x>",
        "<xy id=\"0\"></xy>",
        "<x id=\"0\">",
        "<x id=\"0\"",
        "<x id=\"99999999999999999999999\"></x>",
        "&amp",
        "&eacute;",
        "&#;",
        "&#xZ;",
        "&#12a;",
        "&#xD800;",
        "&#x110000;",
        "&#99999999999;",
    ] {
        assert_eq!(
            read(answer, &kept(), Service::DeepL, true),
            Err(MarkupError::Markup),
            "{answer}"
        );
    }
}

#[test]
fn an_entity_names_one_character() {
    assert_eq!(entity("amp;rest"), Some(('&', "rest")));
    assert_eq!(entity("lt;"), Some(('<', "")));
    assert_eq!(entity("gt;"), Some(('>', "")));
    assert_eq!(entity("#X41;"), Some(('A', "")));
    assert_eq!(entity("#65;"), Some(('A', "")));
    assert_eq!(entity("x41;"), None);
}

#[test]
fn an_id_is_read_among_any_attributes() {
    assert_eq!(id(" id=\"3\""), Some(3));
    assert_eq!(id(" a=\"1\" id='2'"), Some(2));
    assert_eq!(id(" a=\"1\""), None);
    assert_eq!(id(""), None);
    assert_eq!(id(" id=\"+3\""), None);
    assert_eq!(id(" a"), None);
    assert_eq!(id(" a=1"), None);
}

/// What `marker` reads of `after`, the whole of an answer after its `<`.
fn marked(after: &str) -> Option<(usize, &str)> {
    marker(after, "x", &mut Ends::new(after, "x"))
}

#[test]
fn a_marker_is_an_element_of_its_name_alone() {
    assert_eq!(marked("x id=\"0\">a</x>b"), Some((0, "b")));
    assert_eq!(marked("x id=\"0\"/>b"), Some((0, "b")));
    assert_eq!(marked("x/>b"), None);
    assert_eq!(marked("y id=\"0\"></y>"), None);
    assert_eq!(marked("xid=\"0\"></x>"), None);
    assert_eq!(marked("x id=\"0\">a"), None);
    // A tag ends at its first `>`, wherever that is.
    assert_eq!(marked("x a=\">\" id=\"7\">k</x>b"), None);
}

#[test]
fn a_tag_is_read_within_its_most_bytes() {
    // ` id="0" a="…"`, the attributes of a tag, in `bytes` bytes.
    let tag = |bytes: usize| format!(" id=\"0\" a=\"{}\"", "a".repeat(bytes - 12));
    assert_eq!(tag(MOST_TAG).len(), MOST_TAG);
    let at_most = format!("x{}>k</x>b", tag(MOST_TAG));
    assert_eq!(marked(&at_most), Some((0, "b")));
    let under = format!("x{}>k</x>b", tag(MOST_TAG - 1));
    assert_eq!(marked(&under), Some((0, "b")));
    let over = format!("x{}>k</x>b", tag(MOST_TAG + 1));
    assert_eq!(marked(&over), None);
    let empty = format!("x{}/>b", tag(MOST_TAG - 1));
    assert_eq!(marked(&empty), Some((0, "b")));
    assert_eq!(
        read(
            &format!("<x{}></x>", tag(MOST_TAG + 1)),
            &Text::new().keep("k"),
            Service::DeepL,
            true
        ),
        Err(MarkupError::Markup)
    );
}

#[test]
fn each_end_tag_is_found_once_from_places_that_move_on() {
    let answer = "</x>ab</x>cd</x>";
    let mut ends = Ends::new(answer, "x");
    assert_eq!(ends.after(0), Some("ab</x>cd</x>"));
    assert_eq!(ends.after(0), Some("ab</x>cd</x>"));
    // An end tag that starts at the place asked from is the one.
    assert_eq!(ends.after(6), Some("cd</x>"));
    assert_eq!(ends.after(7), Some(""));
    assert_eq!(ends.after(12), Some(""));
    assert_eq!(ends.after(13), None);
    assert_eq!(ends.after(16), None);
    assert_eq!(Ends::new("abc", "x").after(0), None);
    assert_eq!(Ends::new("</span>z", "span").after(0), Some("z"));
    // One place past two end tags passes both.
    assert_eq!(Ends::new(answer, "x").after(7), Some(""));
}

#[test]
fn elements_are_read_to_their_own_ends_in_order() {
    let two = Text::new().keep("{a}").translate(" ").keep("{b}");
    assert_eq!(
        read(
            "<x id=\"1\">one</x> und <x id=\"0\">two</x>!",
            &two,
            Service::DeepL,
            true
        ),
        Ok("{b} und {a}!".to_owned())
    );
    // The second element has no end of its own: the first's is passed.
    assert_eq!(
        read(
            "<x id=\"0\">one</x><x id=\"1\">two",
            &two,
            Service::DeepL,
            true
        ),
        Err(MarkupError::Markup)
    );
}

#[test]
fn a_libretranslate_answer_of_tags_that_do_not_end_is_text() {
    let one = Text::new().keep("{a}");
    let open = "<span translate=\"no\" id=\"0\">";
    let answer = format!(
        "{}<span <span translate=\"no\" id=\"0\"></span>",
        open.repeat(3)
    );
    // The first tag that ends is the element; what it holds is the service's.
    assert_eq!(
        read(&answer, &one, Service::LibreTranslate, true),
        Ok("{a}".to_owned())
    );
    let unended = format!("{}a < b", open.repeat(2));
    assert_eq!(
        read(&unended, &one, Service::LibreTranslate, true),
        Err(MarkupError::Dropped)
    );
    let unclosed = "<span ".repeat(5);
    assert_eq!(
        read(&unclosed, &one, Service::LibreTranslate, true),
        Err(MarkupError::Dropped)
    );
    // An end tag before the element is text, and is passed for its own.
    assert_eq!(
        read(
            "a</span> <span translate=\"no\" id=\"0\">b</span>c",
            &one,
            Service::LibreTranslate,
            true
        ),
        Ok("a</span> {a}c".to_owned())
    );
    assert_eq!(
        read("a</x> <x id=\"0\">b</x>c", &one, Service::DeepL, true),
        Err(MarkupError::Markup)
    );
}

#[test]
fn a_libretranslate_answer_is_read_unescaped() {
    let answer = "Hola <a & <span translate=\"no\" id=\"0\"></span> & <span translate=\"no\" id=\"1\"></span> &amp; <b>";
    assert_eq!(
        read(answer, &kept(), Service::LibreTranslate, true),
        Ok("Hola <a & {a} & <b> &amp; <b>".to_owned())
    );
    assert_eq!(
        read(
            "<span translate=\"no\" id=\"0\"></span>",
            &kept(),
            Service::LibreTranslate,
            true
        ),
        Err(MarkupError::Dropped)
    );
}
