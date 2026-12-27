use lunarlight_http::Retirement;

use super::*;

/// What a stranger's document may say of an operation: the end of a comment in
/// each language, a test rustdoc would run, a link, a tag and a picture.
const SAID: &str = "Ends */ and \"\"\" and ?>.\n\n```\nstd::process::exit(1);\n```\n\n    exit(1);\n\n>>> exit()\n[a](https://evil.example) <script>b</script> ![c](d)\n@internal {@link e}";

/// Every client's file of the operation that is said to do [`SAID`], and that
/// is going, which is explained at an address that holds Markdown.
fn stranger(language: Language, path: &str) -> String {
    let going = Retirement::read("2026-06-30T00:00:00Z", None)
        .and_then(|route| route.explained_at("https://evil.example/*a*"))
        .unwrap();
    let operation = Operation::delete("forget", "/notes")
        .doc(SAID)
        .retired(going);
    let contract = Contract::new().with(operation).unwrap();
    let files = Client::new(language).files(&contract).unwrap();
    if language != Language::Python {
        assert_eq!(unread(language, &files), Vec::<String>::new());
    }
    text(&files, path).to_owned()
}

/// Each line of `client` that holds a word of [`SAID`], without the mark of its
/// comment.
fn said(client: &str) -> Vec<&str> {
    let (_, from) = client.split_once("Ends ").unwrap();
    let (said, _) = from.split_once("e}").unwrap();
    said.lines()
        .map(|line| line.trim_start_matches([' ', '*', '/']))
        .collect()
}

#[test]
fn what_a_stranger_says_of_an_operation_is_plain_text_in_every_language() {
    for (language, path) in [
        (Language::Rust, "client.rs"),
        (Language::TypeScript, "client.ts"),
        (Language::Php, "Client.php"),
        (Language::Python, "client.py"),
    ] {
        let client = stranger(language, path);
        let said = said(&client);
        // No line opens a block of code, or is indented as one.
        assert!(!said.iter().any(|line| line.starts_with("```")), "{client}");
        assert!(said.contains(&"exit(1);"), "{client}");
        for live in ["[a](", "<script>", "![c]", "https://evil", "\n@internal"] {
            assert!(!said.join("\n").contains(live), "{live}: {client}");
        }
        // Nor does a line of Python's run as a test of its own.
        assert!(!said.iter().any(|line| line.starts_with(">>>")), "{client}");
    }
}

#[test]
fn where_a_going_operation_is_explained_is_no_link_where_markdown_is_read() {
    let inert = "explained at https\\://evil.example/\\*a\\*";
    for (language, path) in [
        (Language::Rust, "client.rs"),
        (Language::TypeScript, "client.ts"),
        (Language::Python, "client.py"),
    ] {
        let client = stranger(language, path);
        // Rust writes it in a string, and Python in a docstring, which each
        // write a backslash as two.
        let read = client.replace("\\\\", "\\");
        assert!(read.contains(inert), "{client}");
    }
    let php = stranger(Language::Php, "Client.php");
    assert!(
        php.contains("explained at https://evil.example/*a*')]"),
        "{php}"
    );
}

#[test]
fn a_code_of_a_refusal_is_code_whatever_it_holds() {
    let contract = Contract::new()
        .with(Operation::delete("forget", "/notes").refuses("a`[b](c)", 409))
        .unwrap();
    let files = Client::new(Language::Rust).files(&contract).unwrap();
    assert_eq!(unread(Language::Rust, &files), Vec::<String>::new());
    let client = text(&files, "client.rs");
    assert!(client.contains("/// ``a`[b](c)``."), "{client}");
}
