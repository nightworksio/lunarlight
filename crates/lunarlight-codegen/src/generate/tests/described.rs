//! A description with its Markdown kept, where the generator is asked to.

use super::fenced::{HOSTILE, INFOS, documented};
use super::{model, text};
use crate::doc::blockless;
use crate::generate::{File, Generator};
use crate::language::Language;

/// A schema whose descriptions hold Markdown, a tag, the end of a comment and
/// a character that turns the text around: of a type, of a field and of a
/// variant of a union.
const DESCRIBED: &str = r#"{"$defs": {
    "Pet": {"type": "object", "required": ["name"],
        "description": "A pet.\n\n```\nexit(1);\n```\n\n    exit(2);\n@var int\n**bold** */ \u202ex",
        "properties": {"name": {"type": "string", "description": "See [`exit`] & <b>{@link a}</b>"}}},
    "Shape": {"oneOf": [
        {"type": "object", "description": "A *square*.", "required": ["kind"],
            "properties": {"kind": {"const": "square"}}},
        {"type": "object", "required": ["kind"], "properties": {"kind": {"const": "dot"}}}]}}}"#;

/// The files `language` writes for [`DESCRIBED`] with its Markdown kept.
fn live(language: Language) -> Vec<File> {
    let generator = Generator::new(language).live_markdown();
    generator.files(&model(DESCRIBED)).unwrap()
}

#[test]
fn a_description_keeps_its_markdown_where_the_generator_is_asked_to() {
    let rust = live(Language::Rust);
    let pet = text(&rust, "pet.rs");
    // The fenced block and the indented one are text to rustdoc, which
    // would run either as a test.
    let doc = "/// A pet.\n///\n/// \\`\\`\\`\n/// exit(1);\n/// \\`\\`\\`\n///\n///    exit(2);\n\
               /// @var int\n/// **bold** */ \\u{202e}x\n";
    assert!(pet.contains(doc), "{pet}");
    let field = "See [`exit`] & <b>{@link a}</b>";
    assert!(pet.contains(&format!("    /// {field}\n")), "{pet}");
    let shape = text(&rust, "shape.rs");
    assert!(shape.contains("    /// A *square*.\n"), "{shape}");
    let square = text(&rust, "shape_square.rs");
    assert!(square.contains("/// A *square*.\n"), "{square}");

    let typescript = live(Language::TypeScript);
    let pet = text(&typescript, "pet.ts");
    let block = "/**\n * A pet.\n *\n * ```\n * exit(1);\n * ```\n *\n *     exit(2);\n \
                 * @var int\n * **bold** *\\/ \\u202ex\n */\n";
    assert!(pet.contains(block), "{pet}");
    assert!(pet.contains(&format!("  /** {field} */\n")), "{pet}");

    let php = live(Language::Php);
    let pet = text(&php, "Pet.php");
    assert!(
        pet.contains(" * @var int\n * **bold** *\\/ \\u{202e}x\n */\n"),
        "{pet}"
    );
    assert!(pet.contains(&format!("        /** {field} */\n")), "{pet}");

    let python = live(Language::Python);
    let pet = text(&python, "pet.py");
    assert!(
        pet.contains("    @var int\n    **bold** */ \\u202ex\n    \"\"\"\n"),
        "{pet}"
    );
    assert!(pet.contains(&format!("    \"\"\"{field}\"\"\"\n")), "{pet}");
}

#[test]
fn a_description_is_plain_text_unless_the_generator_is_asked_for_its_markdown() {
    for language in Generator::LANGUAGES {
        let asked = Generator::new(language).live_markdown();
        assert_ne!(asked, Generator::new(language));
        // Asking twice asks for nothing more.
        assert_eq!(asked.clone().live_markdown(), asked);
        let plain = Generator::new(language).files(&model(DESCRIBED)).unwrap();
        assert_ne!(asked.files(&model(DESCRIBED)).unwrap(), plain);
        let said = plain.iter().map(File::text).collect::<String>();
        assert!(!said.contains("```"), "{said}");
        assert!(!said.contains("<b>"), "{said}");
        assert!(!said.contains("**bold**"), "{said}");
        // A schema with no description is written alike by both.
        let bare = model(r#"{"$defs": {"Pet": {"type": "string"}}}"#);
        assert_eq!(asked.files(&bare), Generator::new(language).files(&bare));
    }
}

/// The doc comment Rust writes of a type described as `description` with
/// its Markdown kept, as rustdoc reads it. No line of it opens a block of
/// code: none holds three of a fence's marks in a row, a tab or four
/// spaces in a row, wherever in the line.
fn kept(description: &str) -> Vec<String> {
    let generator = Generator::new(Language::Rust).live_markdown();
    let lines = documented(&generator, description);
    for line in &lines {
        assert!(!line.contains("```") && !line.contains("~~~"), "{line:?}");
        assert!(!line.contains('\t') && !line.contains("    "), "{line:?}");
    }
    let written = blockless(description);
    let expected: Vec<&str> = crate::writer::lines(&written).collect();
    assert_eq!(lines, expected, "{description:?}");
    lines
}

#[test]
fn no_block_of_code_of_markdown_that_is_kept_is_one_in_rust() {
    for description in HOSTILE {
        assert!(!kept(description).is_empty(), "{description:?}");
    }
    assert_eq!(
        kept("A pet.\n\n    ```\n    x\n    ```\n    exit(1);"),
        [
            "A pet.",
            "",
            "   \\`\\`\\`",
            "   x",
            "   \\`\\`\\`",
            "   exit(1);"
        ]
    );
    assert_eq!(
        kept("> ```rust\n> exit(1);\n> ```\n-\t\texit(2);\n>     exit(3);"),
        [
            "> \\`\\`\\`rust",
            "> exit(1);",
            "> \\`\\`\\`",
            "-  exit(2);",
            ">   exit(3);",
        ]
    );
}

#[test]
fn rustdoc_reads_no_fence_of_markdown_that_is_kept_whatever_its_info() {
    for info in INFOS {
        let ticks = format!("\\`\\`\\`{info}");
        let tildes = format!("\\~\\~\\~\\~{info}");
        assert_eq!(
            kept(&format!("```{info}\nx\n```\n~~~~{info}\ny\n~~~~")),
            [
                ticks.as_str(),
                "x",
                "\\`\\`\\`",
                tildes.as_str(),
                "y",
                "\\~\\~\\~\\~"
            ],
            "{info}"
        );
    }
}
