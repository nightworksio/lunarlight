use super::*;

/// The contract of notes, two of whose operations refuse with problems the
/// client tells apart, one of several successes.
fn refusing() -> Contract {
    notes()
        .with(
            Operation::post("ship", "/ship")
                .refuses("NOTE_SHIPPED", 409)
                .refuses("not-found", 404),
        )
        .and_then(|contract| {
            contract.with(
                Operation::post("keep", "/keep")
                    .answers_nothing(200)
                    .answers_nothing(202)
                    .refuses("NOTE_SHIPPED", 409),
            )
        })
        .unwrap()
}

/// The text of the file of `language`'s client of [`refusing`] at `path`.
fn refusing_text(language: Language, path: &str) -> String {
    let files = Client::new(language).files(&refusing()).unwrap();
    text(&files, path).to_owned()
}

#[test]
fn each_client_tells_a_refusal_its_operation_names_from_any_other_error() {
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let files = Client::new(language).files(&refusing()).unwrap();
        let wrong = unread(language, &files);
        assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
    }
    let rust = refusing_text(Language::Rust, "client.rs");
    assert!(rust.contains("    Refused(Refusal, Answer),"));
    assert!(rust.contains("Self::Refused(refusal, _) => write!(f, \"the service refused the request: {}\", refusal.code()),"));
    assert!(rust.contains("#[allow(clippy::enum_variant_names)]\npub enum Refusal {\n    /// `not-found`.\n    NotFound,\n    /// `NOTE_SHIPPED`.\n    NoteShipped,\n}"));
    assert!(rust.contains("Self::NotFound => \"not-found\","));
    assert!(
        rust.contains("return Err(refused_(answer_, &[Refusal::NotFound, Refusal::NoteShipped]));")
    );
    assert!(rust.contains("_ => Err(refused_(answer_, &[Refusal::NoteShipped])),"));
    assert!(rust.contains("fn refused_<E>(answer: Answer, named: &[Refusal]) -> Error<E> {"));
    assert!(rust.contains("return Err(Error::Status(answer_));"));

    let typescript = refusing_text(Language::TypeScript, "client.ts");
    assert!(typescript.contains("export type Refusal = \"not-found\" | \"NOTE_SHIPPED\";"));
    assert!(typescript.contains("readonly refusal: Refusal | undefined;"));
    assert!(
        typescript.contains("throw await _refused(_answer, [\"not-found\", \"NOTE_SHIPPED\"]);")
    );
    assert!(typescript.contains("async function _refused(answer: Response"));
    assert!(typescript.contains("throw new ClientError(_answer.status, await _answer.text());"));
    assert_eq!(typescript.matches("export class ClientError").count(), 1);

    let php = refusing_text(Language::Php, "Refusal.php");
    assert!(php.contains("enum Refusal: string\n{\n    case NotFound = 'not-found';\n    case NoteShipped = 'NOTE_SHIPPED';\n}"));
    let error = refusing_text(Language::Php, "ClientError.php");
    assert!(error.contains("public readonly ?Refusal $refusal = null,"));
    let client = refusing_text(Language::Php, "Client.php");
    assert!(client.contains(
        "throw ClientError::refused($_status, $_answer, [Refusal::NotFound, Refusal::NoteShipped]);"
    ));

    let python = refusing_text(Language::Python, "client.py");
    assert!(python.contains("class Refusal(_enum.Enum):\n    \"\"\"Each problem an operation of the service names, by its code.\"\"\"\n\n    NOT_FOUND = \"not-found\"\n    NOTE_SHIPPED = \"NOTE_SHIPPED\"\n"));
    assert!(python.contains(", refused=(Refusal.NOT_FOUND, Refusal.NOTE_SHIPPED,))"));
    let package = refusing_text(Language::Python, "__init__.py");
    assert!(package.contains("from .client import Refusal as Refusal\n"));
}

#[test]
fn a_client_of_no_refusal_writes_none_of_their_parts() {
    for (language, path) in [
        (Language::Rust, "client.rs"),
        (Language::TypeScript, "client.ts"),
        (Language::Php, "ClientError.php"),
        (Language::Python, "__init__.py"),
    ] {
        let files = written(language);
        assert!(
            !text(&files, path).contains("Refusal"),
            "{}",
            language.name()
        );
        assert!(files.iter().all(|file| file.path != "Refusal.php"));
    }
}

#[test]
fn a_client_that_tells_refusals_apart_reads_the_places_a_422_names_too() {
    let readers = [
        (
            Language::Rust,
            "client.rs",
            "pub fn invalid(&self) -> Option<Invalid> {",
        ),
        (
            Language::TypeScript,
            "client.ts",
            "invalid(): Invalid | undefined {",
        ),
        (
            Language::Php,
            "ClientError.php",
            "public function invalid(): ?array",
        ),
        (
            Language::Python,
            "client.py",
            "def invalid(self) -> tuple[list[tuple[str, str]], bool] | None:",
        ),
    ];
    for (language, path, reader) in readers {
        let file = refusing_text(language, path);
        assert_eq!(file.matches(reader).count(), 1, "{language:?} {path}");
    }
    // The reader follows the body's in TypeScript, and what tells a
    // refusal apart in PHP, or what a dump shows where there is none to tell,
    // each a blank line after it.
    let typescript = refusing_text(Language::TypeScript, "client.ts");
    assert!(
        typescript.contains(
            "    return this.#body;\n  }\n\n  /**\n   * The places of the request's body"
        )
    );
    let reader = "    }\n\n    /**\n     * The places of the request's body";
    let end = "        return ['errors' => $places, 'cut' => $cut];\n    }\n}";
    let php = refusing_text(Language::Php, "ClientError.php");
    assert!(php.contains(&format!(
        "sprintf('the service answered %d', $status));\n{reader}"
    )));
    assert!(php.contains(end));
    let files = written(Language::Php);
    let plain = text(&files, "ClientError.php");
    assert!(plain.contains(&format!(
        "            'body' => strlen($this->body()),\n        ];\n{reader}"
    )));
    assert!(plain.contains(end));
}
