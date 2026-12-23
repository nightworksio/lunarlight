//! A block of code in a description, which rustdoc would run as a test of
//! the crate the types are in.

use super::{model, text};
use crate::generate::Generator;
use crate::inert;
use crate::language::Language;

/// The info strings rustdoc reads a fence as Rust by, with none among
/// them, and some it reads as another language.
pub(super) const INFOS: [&str; 15] = [
    "",
    "rust",
    "should_panic",
    "no_run",
    "ignore",
    "test_harness",
    "compile_fail",
    "standalone_crate",
    "edition2021",
    "ignore-wasm32",
    "json,rust",
    "json",
    "json rust-like",
    "xedition",
    "xignore-",
];

/// Descriptions that hold a block of code as Markdown opens one, each in a
/// way of its own: a fence of either mark and any length, with any info, a
/// line indented by spaces or by a tab, either of them in a quote or in an
/// item of a list, and one within another. The vectors of
/// `generate/rust/block-…` hold what is written of each.
pub(super) const HOSTILE: [&str; 29] = [
    "a\r\nb\rc",
    "   ```\nx\n   ```",
    "   ```\nx\n   ```\n```\ny\n```",
    "  ```\nx\n  ```\ny",
    "a\n    ```\nb",
    "``\nb",
    "```a`\n```\nx\n```",
    "~~~a`\n```\n~~~",
    "```\nx\n`` `\ny\n```",
    "```\nx\n    ```\ny\n```",
    "```\nx\n```\n    std::process::exit(1);",
    "A pet.\n\n    ```\n    x\n    ```\n    std::process::exit(1);",
    "> ```rust\n> std::process::exit(1);\n> ```",
    ">     std::process::exit(1);",
    "- ```rust\n  std::process::exit(1);\n  ```",
    "1. ```\n   std::process::exit(1);\n   ```",
    "- a\n\n      std::process::exit(1);",
    "-     std::process::exit(1);",
    "A pet.\n\n\tstd::process::exit(1);",
    "A pet.\n\n  \tstd::process::exit(1);",
    "-\t\tstd::process::exit(1);",
    "```{.rust}\nstd::process::exit(1);\n```",
    "```{class=rust}\nstd::process::exit(1);\n```",
    "```{.text}\nstd::process::exit(1);\n```",
    "```&#114;ust\nstd::process::exit(1);\n```",
    "```rust,\nstd::process::exit(1);\n```",
    "~~~\nstd::process::exit(1);\n~~~",
    "`````rust\nstd::process::exit(1);\n`````",
    "<!--\n```\n-->\n> ```rust\n> std::process::exit(1);\n> ```\n```",
];

/// The doc comment `generator` writes in Rust of a type described as
/// `description`, as rustdoc reads it: each line without its `///` and the
/// one space after it.
pub(super) fn documented(generator: &Generator, description: &str) -> Vec<String> {
    let schema = serde_json::json!({
        "$defs": {"Pet": {"type": "string", "description": description}}
    });
    let files = generator.files(&model(&schema.to_string())).unwrap();
    text(&files, "pet.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("///"))
        .map(|line| line.strip_prefix(' ').unwrap_or(line).to_owned())
        .collect()
}

/// `description` as a generator asked for nothing writes it in Rust, which
/// is the text [`inert`] makes of it. No line of it opens a block of code
/// in Markdown: none is indented, none holds the marks of a fence, and none
/// starts the quote or the item of a list that either could stand in.
fn plain(description: &str) -> Vec<String> {
    let lines = documented(&Generator::new(Language::Rust), description);
    assert_eq!(lines.join("\n"), inert(description), "{description:?}");
    for line in &lines {
        assert!(
            !line.starts_with([' ', '\t', '`', '~', '>', '-', '+', '*']),
            "{line:?}"
        );
        assert!(!line.contains("```") && !line.contains("~~~"), "{line:?}");
        let numbered = line.trim_start_matches(|one: char| one.is_ascii_digit());
        assert!(
            numbered.len() == line.len() || !numbered.starts_with(['.', ')']),
            "{line:?}"
        );
    }
    lines
}

#[test]
fn no_block_of_code_of_a_description_is_one_as_plain_text() {
    for description in HOSTILE {
        assert!(!plain(description).is_empty(), "{description:?}");
    }
}

#[test]
fn a_fence_of_a_description_is_no_block_of_code_as_plain_text() {
    for info in INFOS {
        let description =
            format!("A pet.\n\n```{info}\nx\n```\n\n   ```{info}\ny\n   ```\n\n~~~{info}\nz\n~~~");
        let label = info.replace('_', "\\_");
        let ticks = format!("\\`\\`\\`{label}");
        let tildes = format!("\\~\\~\\~{label}");
        assert_eq!(
            plain(&description),
            [
                "A pet.",
                "",
                ticks.as_str(),
                "x",
                "\\`\\`\\`",
                "",
                ticks.as_str(),
                "y",
                "\\`\\`\\`",
                "",
                tildes.as_str(),
                "z",
                "\\~\\~\\~",
            ],
            "{info}"
        );
    }
}

#[test]
fn an_indented_block_of_a_description_is_no_block_of_code_as_plain_text() {
    assert_eq!(
        plain("A pet.\n\n    exit(1);\n\n\texit(2);\n\n        exit(3);\n \t exit(4);"),
        [
            "A pet.", "", "exit(1);", "", "exit(2);", "", "exit(3);", "exit(4);"
        ]
    );
    // A fence that is indented as a block of code is neither.
    assert_eq!(
        plain("a\n\n    ```\n    x\n    ```"),
        ["a", "", "\\`\\`\\`", "x", "\\`\\`\\`"]
    );
    // What starts a quote or an item of a list, which a block could stand
    // in, starts neither.
    assert_eq!(
        plain("> ```\n- ```\n+ ```\n* ```\n1. ```\n2) ```"),
        [
            "&gt; \\`\\`\\`",
            "\\- \\`\\`\\`",
            "\\+ \\`\\`\\`",
            "\\* \\`\\`\\`",
            "1\\. \\`\\`\\`",
            "2\\) \\`\\`\\`",
        ]
    );
}

#[test]
fn each_end_of_a_line_of_a_description_ends_a_line_of_plain_text() {
    assert_eq!(
        plain("a\r\n```\rx\r\n```\r\n\r\n    y\r\tz"),
        ["a", "\\`\\`\\`", "x", "\\`\\`\\`", "", "y", "z"]
    );
    assert_eq!(plain("a\r\nb\rc"), ["a", "b", "c"]);
}
