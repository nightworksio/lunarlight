use super::*;
use crate::testing::NewNote;

/// The contract of notes, an operation that answers a list of them, one
/// that reads a list and answers one or nothing, and one that reads and
/// answers a list of one of a few objects.
fn listing() -> Contract {
    [
        Operation::get("list notes", "/notebook").answers_list::<Note>(200),
        Operation::put("replace notes", "/notebook")
            .body_list::<NewNote>()
            .answers_list::<Note>(200)
            .answers_nothing(202),
        Operation::put("draw all", "/shapes")
            .body_list::<Shape>()
            .answers_list::<Shape>(200),
    ]
    .into_iter()
    .try_fold(notes(), Contract::with)
    .unwrap()
}

/// The text of the file of `language`'s client of [`listing`] at `path`.
fn listing_text(language: Language, path: &str) -> String {
    let files = Client::new(language).files(&listing()).unwrap();
    text(&files, path).to_owned()
}

#[test]
fn every_file_of_a_client_of_lists_is_read_back_by_its_grammar() {
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let files = Client::new(language).files(&listing()).unwrap();
        let wrong = unread(language, &files);
        assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
    }
}

#[test]
fn the_rust_client_takes_a_slice_and_answers_a_vec_of_a_list_s_type() {
    let rust = listing_text(Language::Rust, "client.rs");
    assert!(rust.contains(
        "pub async fn list_notes(&self) -> Result<Vec<super::types::Note>, Error<T::Error>> {"
    ));
    assert!(rust.contains("pub async fn replace_notes(&self, body: &[super::types::NewNote]) -> Result<ReplaceNotesAnswer, Error<T::Error>> {"));
    assert!(rust.contains("pub enum ReplaceNotesAnswer {"));
    assert!(rust.contains("    Ok(Vec<super::types::Note>),\n"));
    assert!(rust.contains("    Accepted,\n"));
    assert!(rust.contains("200 => ::serde_json::from_slice(&answer_.body).map(ReplaceNotesAnswer::Ok).map_err(Error::from),"));
    assert!(rust.contains("pub async fn draw_all(&self, body: &[super::types::Shape]) -> Result<Vec<super::types::Shape>, Error<T::Error>> {"));
    // One value is taken by reference and answered as itself.
    assert!(rust.contains("pub async fn write_note(&self, draft: &str, body: &super::types::NewNote) -> Result<super::types::Note, Error<T::Error>> {"));
    assert!(
        rust.contains("pub async fn forget_note(&self, id: &str) -> Result<(), Error<T::Error>> {")
    );
}

#[test]
fn the_typescript_client_takes_a_readonly_array_and_checks_a_list_it_answers() {
    let typescript = listing_text(Language::TypeScript, "client.ts");
    assert!(typescript.contains("async listNotes(): Promise<_types.Note[]> {"));
    assert!(
        typescript
            .contains("    return (await _answered(_answer, \"Note\", true)) as _types.Note[];\n")
    );
    assert!(typescript.contains(
        "async replaceNotes(body: readonly _types.NewNote[]): Promise<{ status: 200; body: _types.Note[] } | { status: 202 }> {"
    ));
    assert!(typescript.contains(
        r#"return { status: 200, body: (await _answered(_answer, "Note", true)) as _types.Note[] };"#
    ));
    assert!(
        typescript
            .contains("async drawAll(body: readonly _types.Shape[]): Promise<_types.Shape[]> {")
    );
    assert!(typescript.contains(
        "async function _answered(answer: Response, name: string, listed = false): Promise<unknown> {"
    ));
    assert!(
        typescript
            .contains("  const type: _Type = listed ? { list: { ref: name } } : { ref: name };\n")
    );
    assert!(typescript.contains("  if (value === undefined || !_holds(type, value)) {\n"));
    // One value is taken and answered as itself.
    assert!(
        typescript.contains("    return (await _answered(_answer, \"Note\")) as _types.Note;\n")
    );
    assert!(
        typescript.contains(
            "async writeNote(draft: string, body: _types.NewNote): Promise<_types.Note> {"
        )
    );
    assert!(typescript.contains("async forgetNote(id: string): Promise<void> {"));
}

#[test]
fn the_php_client_takes_and_answers_a_list_whose_items_it_checks_by_their_class() {
    let php = listing_text(Language::Php, "Client.php");
    assert!(php.contains(" * @return list<\\Contract\\Types\\Note>\n"));
    assert!(php.contains("    public function listNotes(): array\n"));
    assert!(php.contains(r"$_read = Json::readList('\\Contract\\Types\\Note', $_answer);"));
    assert!(php.contains(
        r"if ($_read === null || !array_all($_read, static fn (object $_each): bool => $_each instanceof \Contract\Types\Note)) {"
    ));
    assert!(php.contains(" * @param list<\\Contract\\Types\\NewNote> $body\n"));
    assert!(php.contains(
        " * @return array{status: 200, body: list<\\Contract\\Types\\Note>}|array{status: 202, body: null}\n"
    ));
    assert!(php.contains(
        "    public function replaceNotes(#[\\SensitiveParameter] array $body): array\n"
    ));
    assert!(php.contains(r"$_body = Json::writeList('\\Contract\\Types\\NewNote', $body);"));
    assert!(
        php.contains("    public function drawAll(#[\\SensitiveParameter] array $body): array\n")
    );
    assert!(php.contains(r"$_each instanceof \Contract\Types\Shape)) {"));
    // One value is taken and answered by its class, which PHP declares.
    assert!(php.contains(
        "    public function writeNote(string $draft, #[\\SensitiveParameter] \\Contract\\Types\\NewNote $body): \\Contract\\Types\\Note\n"
    ));
    assert!(php.contains(r"$_body = Json::write('\\Contract\\Types\\NewNote', $body);"));
    assert!(php.contains(r"$_read = Json::read('\\Contract\\Types\\Note', $_answer);"));
    assert!(php.contains(r"if (!($_read instanceof \Contract\Types\Note)) {"));
    assert!(!php.contains("@return \\Contract\\Types\\Note\n"));
    assert!(php.contains("    public function forgetNote(string $id): void\n"));

    let json = listing_text(Language::Php, "Json.php");
    assert!(json.contains("public static function readList(string $type, #[\\SensitiveParameter] string $json): ?array"));
    assert!(json.contains("[$fits, $read] = self::value(['list', self::union($type, $at, '')], $value);\n        return $fits ? $read : null;"));
    assert!(json.contains("public static function writeList(string $type, #[\\SensitiveParameter] array $values): string"));
    assert!(json.contains("if (!array_is_list($values) || !array_all($values, fn (mixed $value): bool => self::holds($item, $value))) {\n            throw new \\TypeError('the body is not a list of its type');"));
    assert!(json.contains("return json_encode(self::out(['list', $item], $values), $flags);"));
}

#[test]
fn the_python_client_takes_and_answers_a_list_it_reads_by_its_hint() {
    let python = listing_text(Language::Python, "client.py");
    assert!(python.contains("def list_notes(self) -> list[_types.Note]:"));
    assert!(
        python.contains(
            r#"return _call(self._transport, "GET", "/notebook", None, list[_types.Note])"#
        )
    );
    assert!(python.contains(
        "def replace_notes(self, *, body: list[_types.NewNote]) -> tuple[_typing.Literal[200], list[_types.Note]] | tuple[_typing.Literal[202], None]:"
    ));
    assert!(python.contains(
        r#"return _calls(self._transport, "PUT", "/notebook", body, {200: list[_types.Note], 202: None})"#
    ));
    assert!(
        python.contains("def draw_all(self, *, body: list[_types.Shape]) -> list[_types.Shape]:")
    );
    // One value is taken and answered as itself.
    assert!(
        python
            .contains("def write_note(self, *, draft: str, body: _types.NewNote) -> _types.Note:")
    );
    assert!(python.contains("def forget_note(self, id: str) -> None:"));
}
