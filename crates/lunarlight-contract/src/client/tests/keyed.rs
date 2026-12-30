use lunarlight_http::Keyed;

use super::*;

/// The contract of an operation whose requests each name a key, one whose
/// may, and one asked with none.
fn asking() -> Contract {
    [
        Operation::post("pay", "/payments/{id}")
            .doc("Pays.")
            .query("by", true)
            .query("note", false)
            .keyed(Keyed::Required),
        Operation::post("note", "/notes")
            .query("tag", false)
            .keyed(Keyed::Optional),
        Operation::delete("clear", "/notes").doc("Clears."),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
    .unwrap()
}

/// The file of `language`'s client of `contract` at `path`, read by its
/// grammar where the tests have one.
fn written(contract: &Contract, language: Language, path: &str) -> String {
    let files = Client::new(language).files(contract).unwrap();
    if language != Language::Python {
        assert_eq!(unread(language, &files), Vec::<String>::new());
    }
    text(&files, path).to_owned()
}

/// Holds that `client` has each of `texts`.
fn has(client: &str, texts: &[&str]) {
    for text in texts {
        assert!(client.contains(text), "{text}\n{client}");
    }
}

#[test]
fn rust_takes_the_key_after_what_is_required_or_last() {
    let client = written(&asking(), Language::Rust, "client.rs");
    has(
        &client,
        &[
            "pub async fn pay(&self, id: &str, by: &str, idempotency_key: &IdempotencyKey, note: Option<&str>) ->",
            "pub async fn note(&self, tag: Option<&str>, idempotency_key: Option<&IdempotencyKey>) ->",
            "pub async fn clear(&self) ->",
            "            body: None,\n            idempotency_key: Some(idempotency_key.clone()),\n        };",
            "            idempotency_key: idempotency_key.cloned(),\n",
            "            idempotency_key: None,\n",
            "    pub idempotency_key: Option<IdempotencyKey>,\n}\n\n",
            "pub struct IdempotencyKey(String);",
        ],
    );
}

#[test]
fn typescript_takes_the_key_after_what_is_required_or_last() {
    let client = written(&asking(), Language::TypeScript, "client.ts");
    has(
        &client,
        &[
            "async pay(id: string, by: string, idempotencyKey: IdempotencyKey, note?: string): Promise<void> {",
            "async note(tag?: string, idempotencyKey?: IdempotencyKey): Promise<void> {",
            "async clear(): Promise<void> {",
            "headers: { accept: \"application/json\", \"idempotency-key\": idempotencyKey.value },",
            "headers: { accept: \"application/json\", ...(idempotencyKey === undefined ? {} : { \"idempotency-key\": idempotencyKey.value }) },",
            "headers: { accept: \"application/json\" },",
            "export class IdempotencyKey {",
        ],
    );
}

#[test]
fn php_takes_the_key_after_what_is_required_or_last() {
    let client = written(&asking(), Language::Php, "Client.php");
    has(
        &client,
        &[
            "public function pay(string $id, string $by, IdempotencyKey $idempotencyKey, ?string $note = null): void",
            "public function note(?string $tag = null, ?IdempotencyKey $idempotencyKey = null): void",
            "public function clear(): void",
            "['accept' => 'application/json'] + ['idempotency-key' => $idempotencyKey->value], null);",
            "['accept' => 'application/json'] + ($idempotencyKey === null ? [] : ['idempotency-key' => $idempotencyKey->value]), null);",
            "['accept' => 'application/json'], null);",
        ],
    );
    let key = written(&asking(), Language::Php, "IdempotencyKey.php");
    has(&key, &["final readonly class IdempotencyKey"]);
}

#[test]
fn python_takes_the_key_by_its_name() {
    let client = written(&asking(), Language::Python, "client.py");
    has(
        &client,
        &[
            "def pay(self, id: str, *, by: str, idempotency_key: IdempotencyKey, note: str | None = None) -> None:",
            "def note(self, *, tag: str | None = None, idempotency_key: IdempotencyKey | None = None) -> None:",
            "def clear(self) -> None:",
            "None, None, {\"idempotency-key\": idempotency_key.value})",
            "None, None, ({} if idempotency_key is None else {\"idempotency-key\": idempotency_key.value}))",
            "import urllib.parse as _parse\nimport uuid as _uuid\n",
            "class IdempotencyKey:",
        ],
    );
    let package = written(&asking(), Language::Python, "__init__.py");
    has(
        &package,
        &["from .client import IdempotencyKey as IdempotencyKey\n"],
    );
}

#[test]
fn a_guarded_client_sends_its_credential_and_the_key() {
    let guarded = asking().guarded_by(Carrier::header("X-Token")).unwrap();
    let credential = "            credential: self.credential.clone(),\n            idempotency_key: Some(idempotency_key.clone()),\n";
    has(
        &written(&guarded, Language::Rust, "client.rs"),
        &[credential],
    );
    has(
        &written(&guarded, Language::TypeScript, "client.ts"),
        &["...this.#credentialed(), \"idempotency-key\": idempotencyKey.value },"],
    );
    has(
        &written(&guarded, Language::Php, "Client.php"),
        &["+ $this->_credentialed() + ['idempotency-key' => $idempotencyKey->value]"],
    );
    has(
        &written(&guarded, Language::Python, "client.py"),
        &[
            "self._credentialed() | {\"idempotency-key\": idempotency_key.value})",
            "self._credentialed() | ({} if idempotency_key is None else {",
        ],
    );
}

#[test]
fn each_client_says_what_its_key_is_for_and_one_of_no_key_says_nothing() {
    let plain = Contract::new()
        .with(Operation::delete("clear", "/notes"))
        .unwrap();
    for (language, path, mark) in [
        (Language::Rust, "client.rs", "    /// "),
        (Language::TypeScript, "client.ts", "   * "),
        (Language::Php, "Client.php", "     * "),
        (Language::Python, "client.py", "        "),
    ] {
        let client = written(&asking(), language, path);
        let pays = client.find("Pays.").unwrap();
        let said = client
            .find(&format!("\n{mark}The key names the request"))
            .unwrap();
        assert!(pays < said, "{path}");
        assert_eq!(client.matches("A key names the request").count(), 1);
        let files = Client::new(language).files(&plain).unwrap();
        for file in &files {
            let none = !file.text.to_lowercase().contains("idempotency");
            assert!(none && !file.text.contains("uuid"), "{}", file.path);
        }
    }
}
