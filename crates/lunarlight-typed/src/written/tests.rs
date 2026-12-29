use super::*;
use crate::{Described, Typed};

/// `pieces` joined in an array of the length they measure, as a text.
fn joined<const N: usize>(pieces: &[&str]) -> String {
    assert_eq!(Types::measure(pieces), N, "{pieces:?}");
    let bytes = Types::join::<N>(pieces);
    Types::text(&bytes).to_owned()
}

/// A type whose name is not its name in Rust.
struct Owner;

impl Typed for Owner {
    const NAME: &str = "Person";
    const SCHEMA: &str =
        r#"{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}"#;
}

/// A type that refers to it by its `NAME`.
struct Note;

impl Typed for Note {
    const NAME: &str = "Note";
    const SCHEMA: &str = {
        const PIECES: &[&str] = &[
            r#"{"type":"object","properties":{"owner":{"$ref":"#,
            <Owner as Typed>::NAME,
            r#"},"seen":{"type":"array","items":{"$ref":"#,
            <Owner as Typed>::NAME,
            "}}}}",
        ];
        const BYTES: &[u8] = &Types::join::<{ Types::measure(PIECES) }>(PIECES);
        Types::text(BYTES)
    };

    fn uses(types: &mut Types) {
        types.add::<Owner>();
    }
}

#[test]
fn a_reference_says_the_name_its_type_is_held_by() {
    assert_eq!(
        Note::SCHEMA,
        r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Person"},"seen":{"type":"array","items":{"$ref":"#/$defs/Person"}}}}"##
    );
    let note = Described::of::<Note>();
    let names: Vec<&str> = note.types().each().map(|(name, _)| name).collect();
    assert_eq!(names, ["Note", "Person"]);
    // The document is read as a schema, each reference found in `$defs`.
    let document = note.document().expect("the references resolve");
    assert!(document.contains(r#""$defs":{"Person":"#), "{document}");
}

#[test]
fn the_pieces_at_even_places_are_written_as_they_are_and_each_at_an_odd_one_as_a_place() {
    assert_eq!(joined::<0>(&[]), "");
    assert_eq!(joined::<4>(&["{\"a\""]), "{\"a\"");
    assert_eq!(joined::<14>(&["[", "Ab", "]"]), r##"["#/$defs/Ab"]"##);
    assert_eq!(joined::<10>(&["", ""]), r##""#/$defs/""##);
    assert_eq!(
        joined::<25>(&["[", "A", ",", "B", "]"]),
        r##"["#/$defs/A","#/$defs/B"]"##
    );
    // A name of a character of more than one byte is written whole.
    assert_eq!(joined::<14>(&["[", "Ä", "]"]), r##"["#/$defs/Ä"]"##);
}

#[test]
fn a_name_is_escaped_as_a_json_string_is() {
    let mut every: String = (0_u8..0x80).map(char::from).collect();
    every.push('é');
    let pieces = ["", every.as_str()];
    let length = Types::measure(&pieces);
    // Room enough for the 129 characters, each escaped.
    let bytes = Types::join::<1024>(&pieces);
    let (written, rest) = bytes.split_at(length);
    assert!(rest.iter().all(|byte| *byte == 0), "{length}");
    let expected = lunarlight_json::quoted(&format!("{DEFS}{every}"));
    assert_eq!(Types::text(written), expected);
}

#[test]
fn an_array_of_another_length_is_no_schema_that_is_read() {
    let pieces = ["[", "Ä", "]"];
    // Cut within the `Ä`, it is no text.
    assert_eq!(Types::text(&Types::join::<11>(&pieces)), "");
    // Cut after it, it is the first of the bytes.
    assert_eq!(Types::text(&Types::join::<12>(&pieces)), "[\"#/$defs/Ä");
    // Longer, zero bytes follow.
    assert_eq!(
        Types::text(&Types::join::<16>(&pieces)),
        "[\"#/$defs/Ä\"]\0\0"
    );
    assert_eq!(Types::text(&[0xff]), "");
}
