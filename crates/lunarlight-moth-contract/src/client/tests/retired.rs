use lunarlight_http::Retirement;

use super::*;

/// The day the operations of these tests are deprecated from.
const SINCE: &str = "2026-06-30T00:00:00Z";

/// The contract of two operations that are going, one documented and said
/// whole, one with its day of deprecation alone, and one that stays.
fn retiring() -> Contract {
    let whole = Retirement::read(SINCE, Some("2027-06-30T00:00:00Z"))
        .and_then(|route| route.followed_by("/v2/notes"))
        .and_then(|route| route.explained_at("/changes"))
        .unwrap();
    let bare = Retirement::read(SINCE, None).unwrap();
    [
        Operation::delete("forget", "/v1/notes")
            .doc("Forgets every note.")
            .retired(whole),
        Operation::delete("drop", "/v1/drafts").retired(bare),
        Operation::delete("clear", "/v2/notes").doc("Clears."),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
    .unwrap()
}

/// The file of `language`'s client of [`retiring`] at `path`, read by its
/// grammar where the tests have one.
fn retiring_text(language: Language, path: &str) -> String {
    let files = Client::new(language).files(&retiring()).unwrap();
    if language != Language::Python {
        assert_eq!(unread(language, &files), Vec::<String>::new());
    }
    text(&files, path).to_owned()
}

#[test]
fn rust_marks_a_function_deprecated_with_what_is_said_of_it() {
    let client = retiring_text(Language::Rust, "client.rs");
    assert!(client.contains(
        "    #[deprecated(note = \"since 2026-06-30T00:00:00Z; gone at 2027-06-30T00:00:00Z; /v2/notes follows it; explained at /changes\")]\n    pub async fn forget("
    ));
    assert!(client.contains(
        "    #[deprecated(note = \"since 2026-06-30T00:00:00Z\")]\n    pub async fn drop("
    ));
    assert_eq!(client.matches("deprecated").count(), 2);
}

#[test]
fn typescript_documents_a_method_deprecated() {
    let client = retiring_text(Language::TypeScript, "client.ts");
    assert!(client.contains(
        "  /**\n   * Forgets every note.\n   *\n   * @deprecated since 2026-06-30T00:00:00Z; gone at 2027-06-30T00:00:00Z; /v2/notes follows it; explained at /changes\n   */\n  async forget("
    ));
    assert!(client.contains("  /** @deprecated since 2026-06-30T00:00:00Z */\n  async drop("));
    assert!(client.contains("  /** Clears. */\n  async clear("));
    assert_eq!(client.matches("deprecated").count(), 2);
}

#[test]
fn php_marks_a_method_deprecated_for_its_callers_and_its_tools() {
    let client = retiring_text(Language::Php, "Client.php");
    assert!(client.contains(
        "     */\n    #[\\Deprecated('since 2026-06-30T00:00:00Z; gone at 2027-06-30T00:00:00Z; /v2/notes follows it; explained at /changes')]\n    public function forget("
    ));
    assert!(
        client.contains(
            "    #[\\Deprecated('since 2026-06-30T00:00:00Z')]\n    public function drop("
        )
    );
    assert_eq!(client.matches("Deprecated").count(), 2);
}

#[test]
fn python_says_in_a_docstring_that_a_function_is_deprecated() {
    let client = retiring_text(Language::Python, "client.py");
    assert!(client.contains(
        "    def forget(self) -> None:\n        \"\"\"Forgets every note.\n\n        Deprecated since 2026-06-30T00:00:00Z; gone at 2027-06-30T00:00:00Z; /v2/notes follows it; explained at /changes.\n        \"\"\"\n"
    ));
    assert!(client.contains(
        "    def drop(self) -> None:\n        \"\"\"Deprecated since 2026-06-30T00:00:00Z.\"\"\"\n"
    ));
    assert_eq!(client.matches("Deprecated").count(), 2);
}
