use super::*;

mod alone;

/// The contract of notes and an operation that streams notes as
/// server-sent events.
fn streaming() -> Contract {
    notes()
        .with(
            Operation::get("follow notes", "/notes/events")
                .streams::<Note>(200)
                .refuses("NOT_FOLLOWED", 409),
        )
        .unwrap()
}

/// The text of the file of `language`'s client of [`streaming`] at
/// `path`.
fn streaming_text(language: Language, path: &str) -> String {
    let files = Client::new(language).files(&streaming()).unwrap();
    text(&files, path).to_owned()
}

#[test]
fn each_client_hands_a_stream_of_events_over_unread_with_the_type_of_each_one() {
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let files = Client::new(language).files(&streaming()).unwrap();
        let wrong = unread(language, &files);
        assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
    }
    let rust = streaming_text(Language::Rust, "client.rs");
    assert!(rust.contains("pub trait Streams: Transport {"));
    assert!(rust.contains("impl<T: Streams> Client<T> {\n    /// # Errors\n    ///\n    /// [`Error`] where the request was not sent, or the service did not answer with a success.\n    pub async fn follow_notes(&self) -> Result<Events<T::Stream, super::types::Note>, Error<T::Error>> {"));
    assert!(rust.contains("let opened_ = self.0.open(request_).await.map_err(Error::Transport)?;"));
    assert!(
        rust.contains("Ok(opened) => Ok(Events { opened, event: ::std::marker::PhantomData }),")
    );
    assert!(rust.contains("Err(answer_) => Err(refused_(answer_, &[Refusal::NotFollowed])),"));
    assert_eq!(rust.matches("impl<T: Transport> Client<T> {").count(), 1);
    assert!(
        rust.contains("fn header_(headers: &[(String, String)], name: &str) -> Option<String> {")
    );

    let typescript = streaming_text(Language::TypeScript, "client.ts");
    assert!(typescript.contains("async followNotes(): Promise<Events<_types.Note>> {"));
    assert!(typescript.contains(r#"headers: { accept: "text/event-stream" },"#));
    assert!(typescript.contains(r#"return _events<_types.Note>(_answer, "Note");"#));
    assert!(typescript.contains("export interface Events<E> {"));
    assert!(typescript.contains("function _fileName(headers: Headers): string | undefined {"));

    let php = streaming_text(Language::Php, "Client.php");
    assert!(php.contains("@return Events<\\Contract\\Types\\Note>"));
    assert!(php.contains("public function followNotes(): Events"));
    assert!(php.contains("[$_status, $_headers, $_body] = $this->transport->open('GET', $_target, ['accept' => 'text/event-stream'], null);"));
    assert!(php.contains(r"$_read = Json::read('\\Contract\\Types\\Note', $_data);"));
    for path in ["Events.php", "Headers.php", "Opened.php", "Streams.php"] {
        assert!(!streaming_text(Language::Php, path).is_empty(), "{path}");
    }

    let python = streaming_text(Language::Python, "client.py");
    assert!(python.contains("def follow_notes(self) -> Events[_types.Note]:"));
    assert!(python.contains("return _events(self._transport, \"GET\", \"/notes/events\", None, _types.Note, refused=(Refusal.NOT_FOLLOWED,))"));
    assert!(python.contains("class Events[E]:"));
    assert!(python.contains("def _header(headers: dict[str, str], name: str) -> str | None:"));
    let package = streaming_text(Language::Python, "__init__.py");
    assert!(package.contains("from .client import Events as Events\nfrom .client import Opened as Opened\nfrom .client import Refusal as Refusal\nfrom .client import Streams as Streams\n"));
}

#[test]
fn a_client_of_no_stream_writes_none_of_its_parts() {
    for (language, path) in [
        (Language::Rust, "client.rs"),
        (Language::TypeScript, "client.ts"),
        (Language::Python, "client.py"),
    ] {
        let files = written(language);
        let text = text(&files, path);
        assert!(!text.contains("Streams"), "{}", language.name());
        assert!(!text.contains("Opened"), "{}", language.name());
        assert!(!text.contains("Download"), "{}", language.name());
    }
    assert!(
        written(Language::Php)
            .iter()
            .all(|file| file.path != "Streams.php")
    );
}

/// The contract of notes, an operation that answers a file in memory, and
/// one that streams it.
fn filing() -> Contract {
    [
        Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory),
        Operation::get("download note", "/notes/{id}/download").answers_file(200, Held::Stream),
    ]
    .into_iter()
    .try_fold(notes(), Contract::with)
    .unwrap()
}

#[test]
fn each_client_answers_a_file_in_memory_or_hands_it_over_unread() {
    let written = |language: Language| Client::new(language).files(&filing()).unwrap();
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let wrong = unread(language, &written(language));
        assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
    }
    let files = written(Language::Rust);
    let rust = text(&files, "client.rs");
    assert!(rust.contains(
        "pub async fn export_note(&self, id: &str) -> Result<Download, Error<T::Error>> {"
    ));
    assert!(rust.contains("pub async fn download_note(&self, id: &str) -> Result<Opened<T::Stream>, Error<T::Error>> {"));
    assert!(rust.contains("accept: \"*/*\","));
    assert!(rust.contains("accept: \"application/json\","));
    assert!(rust.contains("Ok(opened) => Ok(opened),"));
    assert!(rust.contains("bytes: answer_.body,"));
    assert!(rust.contains("pub struct Download {"));
    assert!(rust.contains("fn file_name_(headers: &[(String, String)]) -> Option<String> {"));
    assert!(!rust.contains("pub struct Events"));

    let files = written(Language::TypeScript);
    let typescript = text(&files, "client.ts");
    assert!(typescript.contains("async exportNote(id: string): Promise<Download> {"));
    assert!(typescript.contains("return await _download(_answer);"));
    assert!(typescript.contains("async downloadNote(id: string): Promise<Opened> {"));
    assert!(typescript.contains("return new Opened(_answer);"));
    assert!(typescript.contains(r#"headers: { accept: "*/*" },"#));
    assert!(typescript.contains("function _fileName(headers: Headers): string | undefined {"));
    assert!(!typescript.contains("export interface Events"));

    let files = written(Language::Php);
    let php = text(&files, "Client.php");
    assert!(php.contains("public function exportNote(string $id): Download"));
    assert!(php.contains("[$_status, $_answer, $_headers] = $this->transport->send('GET', $_target, ['accept' => '*/*'], null);"));
    assert!(php.contains("return new Opened($_status, $_headers, $_body);"));
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    for path in ["Download.php", "Headers.php", "Opened.php", "Streams.php"] {
        assert!(paths.contains(&path), "{path}");
    }
    assert!(!paths.contains(&"Events.php"));

    let files = written(Language::Python);
    let python = text(&files, "client.py");
    assert!(python.contains("def export_note(self, id: str) -> Download:"));
    assert!(python.contains(
        r#"return _download(self._transport, "GET", "/notes/" + _segment(id) + "/export", None, None)"#
    ));
    assert!(python.contains("def download_note(self, id: str) -> Opened:"));
    assert!(python.contains(
        r#"return _open(self._transport, "GET", "/notes/" + _segment(id) + "/download", None, None)"#
    ));
    assert!(text(&files, "__init__.py").contains(
        "from .client import Download as Download\nfrom .client import Opened as Opened\nfrom .client import Streams as Streams\n"
    ));
}

/// The contract of notes, an operation that answers a picture in memory,
/// and one that streams a document.
fn picturing() -> Contract {
    [
        Operation::get("show picture", "/notes/{id}/picture").answers_file_of(
            200,
            Held::Memory,
            "image/png",
        ),
        Operation::get("print note", "/notes/{id}/print").answers_file_of(
            200,
            Held::Stream,
            "application/pdf",
        ),
    ]
    .into_iter()
    .try_fold(notes(), Contract::with)
    .unwrap()
}

#[test]
fn each_client_asks_for_the_content_type_of_a_file_of_one() {
    let written = |language: Language| Client::new(language).files(&picturing()).unwrap();
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let wrong = unread(language, &written(language));
        assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
    }
    let files = written(Language::Rust);
    let rust = text(&files, "client.rs");
    assert!(rust.contains(
        "pub async fn show_picture(&self, id: &str) -> Result<Download, Error<T::Error>> {"
    ));
    assert!(rust.contains("accept: \"image/png\","));
    assert!(rust.contains("accept: \"application/pdf\","));
    assert!(rust.contains("accept: \"application/json\","));
    assert!(!rust.contains("accept: \"*/*\","));

    let files = written(Language::TypeScript);
    let typescript = text(&files, "client.ts");
    assert!(typescript.contains("async showPicture(id: string): Promise<Download> {"));
    assert!(typescript.contains(r#"headers: { accept: "image/png" },"#));
    assert!(typescript.contains(r#"headers: { accept: "application/pdf" },"#));
    assert!(!typescript.contains(r#"accept: "*/*""#));

    let files = written(Language::Php);
    let php = text(&files, "Client.php");
    assert!(php.contains("public function showPicture(string $id): Download"));
    assert!(
        php.contains("$this->transport->send('GET', $_target, ['accept' => 'image/png'], null);")
    );
    assert!(php.contains("['accept' => 'application/pdf']"));
    assert!(!php.contains("'accept' => '*/*'"));

    let files = written(Language::Python);
    let python = text(&files, "client.py");
    assert!(python.contains(
        r#"return _download(self._transport, "GET", "/notes/" + _segment(id) + "/picture", None, None, accept="image/png")"#
    ));
    assert!(python.contains(
        r#"return _open(self._transport, "GET", "/notes/" + _segment(id) + "/print", None, None, accept="application/pdf")"#
    ));
    assert!(python.contains(
        "    refused: tuple[_enum.Enum, ...] = (),\n    accept: str = \"*/*\",\n) -> _typing.Any:\n    \"\"\"Sends a request that asks for `accept`, whose answer is a file, and"
    ));
    assert!(python.contains(
        "    _, answer, answered = _sent(\n        transport, method, target, body, credentialed, refused, accept\n    )\n"
    ));
    // An answer that is no file is asked for as its sender asks.
    assert!(
        python.contains(
            "_call(self._transport, \"DELETE\", \"/notes/\" + _segment(id), None, None)\n"
        )
    );
}

#[test]
fn a_file_of_one_content_type_is_asked_for_with_a_credential_and_its_refusals() {
    let contract = Contract::new()
        .guarded_by(Carrier::bearer())
        .unwrap()
        .with(
            Operation::get("show picture", "/pictures/{id}")
                .answers_file_of(200, Held::Memory, "image/png")
                .refuses("NOT_DRAWN", 404),
        )
        .unwrap();
    let files = Client::new(Language::Python).files(&contract).unwrap();
    let python = text(&files, "client.py");
    assert!(
        python.contains(
            r#"None, None, self._credentialed(), refused=(Refusal.NOT_DRAWN,), accept="image/png")"#
        ),
        "{python}"
    );
}

#[test]
fn a_client_of_a_file_in_memory_alone_writes_the_file_and_how_its_name_is_read() {
    let contract = Contract::new()
        .with(Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory))
        .unwrap();
    let written = |language: Language| Client::new(language).files(&contract).unwrap();
    let files = written(Language::Rust);
    let rust = text(&files, "client.rs");
    assert!(rust.contains("pub struct Download {"));
    assert!(
        rust.contains("fn header_(headers: &[(String, String)], name: &str) -> Option<String> {")
    );

    let files = written(Language::TypeScript);
    let typescript = text(&files, "client.ts");
    assert!(typescript.contains("export class Download {"));
    assert!(typescript.contains("function _fileName(headers: Headers): string | undefined {"));

    let files = written(Language::Python);
    let python = text(&files, "client.py");
    assert!(python.contains("class Download(_Unpickled):"));
    assert!(python.contains("def _header(headers: dict[str, str], name: str) -> str | None:"));

    let files = written(Language::Php);
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"Download.php"));
    assert!(paths.contains(&"Headers.php"));
}
