use super::*;

/// The contract of notes, with an operation that declines a save with the
/// note that is there, on a status it refuses a problem on too.
fn declining() -> Contract {
    let save = Operation::put("save note", "/saved/{id}")
        .body::<Note>()
        .answers::<Note>(200)
        .declines::<Note>(409)
        .refuses("NOTE_LOCKED", 409);
    notes().with(save).unwrap()
}

#[test]
fn each_client_answers_with_what_a_request_is_declined_with_and_a_problem_is_an_error() {
    let contract = declining();
    let client = |language, path: &str| {
        let files = Client::new(language).files(&contract).unwrap();
        if language != Language::Python {
            assert_eq!(unread(language, &files), Vec::<String>::new());
        }
        text(&files, path).to_owned()
    };
    let rust = client(Language::Rust, "client.rs");
    let typescript = client(Language::TypeScript, "client.ts");
    let php = client(Language::Php, "Client.php");
    let python = client(Language::Python, "client.py");
    for (written, lines) in [
        (
            &rust,
            [
                "        match answer_.status {\n            _ if problem_(&answer_) => Err(refused_(answer_, &[Refusal::NoteLocked])),\n            200 => ",
                "409 => ::serde_json::from_slice(&answer_.body).map(SaveNoteAnswer::Conflict).map_err(Error::from),",
                "    /// Answered on `409`.\n    Conflict(super::types::Note),",
                "fn problem_(answer: &Answer) -> bool {",
            ],
        ),
        (
            &typescript,
            [
                "Promise<{ status: 200; body: _types.Note } | { status: 409; body: _types.Note }> {",
                "    if (_problem(_answer)) {\n      throw await _refused(_answer, [\"NOTE_LOCKED\"]);",
                "      case 409:\n        return { status: 409, body: (await _answered(_answer, \"Note\")) as _types.Note };",
                "function _problem(answer: Response): boolean {",
            ],
        ),
        (
            &php,
            [
                "@return array{status: 200, body: \\Contract\\Types\\Note}|array{status: 409, body: \\Contract\\Types\\Note}",
                "[$_status, $_answer, $_headers] = $this->transport->send('PUT', ",
                "        if (Json::problem($_headers)) {\n            throw ClientError::refused($_status, $_answer, [Refusal::NoteLocked]);",
                "if ($_status === 409) {",
            ],
        ),
        (
            &python,
            [
                "tuple[_typing.Literal[200], _types.Note] | tuple[_typing.Literal[409], _types.Note]",
                "{200: _types.Note, 409: _types.Note}",
                "    declined = [status for status in hints if status >= 400]\n",
                "    if wrong or (declined and _problem(answered)):\n",
            ],
        ),
    ] {
        for line in lines {
            assert!(written.contains(line), "{line}\n{written}");
        }
    }
    let json = client(Language::Php, "Json.php");
    assert!(
        json.contains(
            "public static function problem(#[\\SensitiveParameter] array $headers): bool"
        )
    );
}

#[test]
fn a_client_of_no_answer_beside_success_tells_no_problem_from_one() {
    for (language, path) in [
        (Language::Rust, "client.rs"),
        (Language::TypeScript, "client.ts"),
    ] {
        let files = written(language);
        assert!(
            !text(&files, path).contains("problem_("),
            "{}",
            language.name()
        );
        assert!(
            !text(&files, path).contains("_problem("),
            "{}",
            language.name()
        );
    }
}
