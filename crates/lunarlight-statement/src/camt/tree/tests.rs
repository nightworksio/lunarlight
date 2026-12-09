use lunarlight_xml::Event;

use super::*;
use crate::testing::tree;

/// The first error reading `text` to its end gives, in this crate's words.
fn refusal(text: &str, limits: &Limits) -> Error {
    let mut source = reader(text, limits);
    loop {
        match source.read() {
            Ok(Event::Eof) => panic!("{text:?} is read"),
            Ok(_) => {}
            Err(error) => return refused(error),
        }
    }
}

#[test]
fn an_entity_a_document_would_have_to_declare_is_refused() {
    let limits = Limits::default();
    assert_eq!(
        refusal("<a>\n&bank;</a>", &limits),
        Error::Entity { line: 2 }
    );
    assert_eq!(refusal("<a>&nbsp;</a>", &limits), Error::Entity { line: 1 });
    assert_eq!(
        refusal("<a>\n\n&#0;</a>", &limits),
        Error::Malformed { line: 3 }
    );
    assert_eq!(
        refusal("<a>&#xZZ;</a>", &limits),
        Error::Malformed { line: 1 }
    );
}

#[test]
fn a_document_type_is_refused_before_anything_it_declares_is_read() {
    let limits = Limits::default();
    let bomb = "<?xml version=\"1.0\"?>\n<!DOCTYPE a [\n<!ENTITY x \"xxxxxxxxxx\">\n\
                <!ENTITY y \"&x;&x;&x;&x;&x;&x;&x;&x;\">\n]>\n<a>&y;</a>";
    assert_eq!(refusal(bomb, &limits), Error::Dtd { line: 2 });
    let external = "<!DOCTYPE a SYSTEM \"file:///etc/passwd\"><a/>";
    assert_eq!(refusal(external, &limits), Error::Dtd { line: 1 });
}

/// A document the reader refuses for anything but a document type, an
/// entity or the depth is malformed, at the line where it goes wrong.
/// Only one with no element at all is no message.
#[test]
fn a_document_that_is_not_well_formed_is_refused_with_its_line() {
    let limits = Limits::default();
    let malformed = [
        ("<a>\n<b>\n</a>", 3),
        ("<a>\n<b></b>", 2),
        ("<a></a>\n</a>", 2),
        ("<a>\n<b", 2),
        ("<a b=\"1\" b=\"2\"/>", 1),
        ("\n<a b=1/>", 2),
        ("<a/>\n<a/>", 2),
        ("<a/>\nb", 2),
        ("<a>]]></a>", 1),
    ];
    for (text, line) in malformed {
        assert_eq!(
            refusal(text, &limits),
            Error::Malformed { line },
            "{text:?}"
        );
    }
    assert_eq!(
        refusal("<?xml version=\"1.0\"?>", &limits),
        Error::NotThisFormat
    );
}

#[test]
fn elements_nest_no_deeper_than_the_limit() {
    let limits = Limits {
        depth: 2,
        ..Limits::default()
    };
    assert_eq!(
        refusal("<a><b><c/></b></a>", &limits),
        Error::TooDeep { limit: 2 }
    );
    let mut source = reader("<a><b>x</b><b/></a>", &limits);
    let Ok(Event::Start(root)) = source.read() else {
        panic!("a opens")
    };
    assert_eq!(
        source.complete(root).map(|root| root.children().count()),
        Ok(2)
    );
}

/// Each element of a tree is held to the limit on its own text, and the
/// text of the elements in it is theirs.
#[test]
fn the_text_of_one_element_is_no_longer_than_the_field_limit() {
    let text = "<a>ab&amp;c<b>cd</b></a>";
    assert_eq!(held(&tree(text), text, 4), Ok(()));
    let long = "<a>\nab<b>cd</b>\nc&amp;c</a>";
    assert_eq!(
        held(&tree(long), long, 4),
        Err(Error::FieldTooLong { line: 2, limit: 4 })
    );
    let inner = "<a>ab<b>\n\ncdefg</b></a>";
    assert_eq!(
        held(&tree(inner), inner, 4),
        Err(Error::FieldTooLong { line: 1, limit: 4 })
    );
    let cdata = "<a>ab<!--c--><?p?><![CDATA[cde]]></a>";
    assert_eq!(
        held(&tree(cdata), cdata, 4),
        Err(Error::FieldTooLong { line: 1, limit: 4 })
    );
    assert_eq!(held(&tree(cdata), cdata, 5), Ok(()));
}

#[test]
fn a_tree_answers_what_it_states_and_its_currency() {
    let read = tree(
        "<Ntry><ns2:Amt xmlns:ns2=\"urn:x\" ns2:Ccy=\"EUR\" other='1'>1.00</ns2:Amt>\
         <Dt> <Dt>a</Dt> </Dt><Dt><Dt>b</Dt></Dt><E> </E></Ntry>",
    );
    let amount = read.child("Amt").unwrap();
    assert_eq!(amount.currency(), Some("EUR"));
    assert_eq!(read.currency(), None);
    assert_eq!(read.stated(&["Amt"]).as_deref(), Some("1.00"));
    assert_eq!(read.stated(&["Dt", "Dt"]).as_deref(), Some("a"));
    assert_eq!(read.stated(&["E"]), None);
    assert_eq!(read.stated(&["Nope"]), None);
    assert_eq!(read.stated(&["Dt"]), None);
}

#[test]
fn every_other_refusal_of_the_reader_is_malformed() {
    let limits = Limits::default();
    let cases = [
        "<a b='1' b='2'/>",
        "<a>&#0;</a>",
        "<a></b>",
        "<a>",
        "<a/><a/>",
        "<a/>x",
        "<a <b/>",
    ];
    for text in cases {
        assert!(
            matches!(refusal(text, &limits), Error::Malformed { .. }),
            "{text:?}"
        );
    }
}
