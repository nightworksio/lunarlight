use super::*;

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

    let typescript = streaming_text(Language::TypeScript, "client.ts");
    assert!(typescript.contains("async followNotes(): Promise<Events<_types.Note>> {"));
    assert!(typescript.contains(r#"headers: { accept: "text/event-stream" },"#));
    assert!(typescript.contains(r#"return _events<_types.Note>(_answer, "Note");"#));
    assert!(typescript.contains("export interface Events<E> {"));

    let php = streaming_text(Language::Php, "Client.php");
    assert!(php.contains("@return Events<\\Contract\\Types\\Note>"));
    assert!(php.contains("public function followNotes(): Events"));
    assert!(php.contains("[$_status, $_headers, $_body] = $this->transport->open('GET', $_target, ['accept' => 'text/event-stream'], null);"));
    assert!(php.contains(r"$_read = Json::read('\\Contract\\Types\\Note', $_data);"));
    for path in ["Events.php", "Opened.php", "Streams.php"] {
        assert!(!streaming_text(Language::Php, path).is_empty(), "{path}");
    }

    let python = streaming_text(Language::Python, "client.py");
    assert!(python.contains("def follow_notes(self) -> Events[_types.Note]:"));
    assert!(python.contains("return _events(self._transport, \"GET\", \"/notes/events\", None, _types.Note, refused=(Refusal.NOT_FOLLOWED,))"));
    assert!(python.contains("class Events[E]:"));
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
    assert!(typescript.contains("return _opened(_answer);"));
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

/// The contract of notes and `operation`.
fn with(operation: Operation) -> Contract {
    notes().with(operation).unwrap()
}

/// The paths of the files of the PHP client of `contract`.
fn php_paths(contract: &Contract) -> Vec<String> {
    let files = Client::new(Language::Php).files(contract).unwrap();
    files.into_iter().map(|file| file.path).collect()
}

/// Fails unless `text` holds each of `held` and none of `left`.
fn holds(text: &str, held: &[&str], left: &[&str]) {
    for part in held {
        assert!(text.contains(part), "no {part}\n{text}");
    }
    for part in left {
        assert!(!text.contains(part), "{part}\n{text}");
    }
}

#[test]
fn a_client_of_events_alone_reads_a_header_and_writes_no_file() {
    let contract = streaming();
    let written = |language, path| {
        let files = Client::new(language).files(&contract).unwrap();
        text(&files, path).to_owned()
    };
    holds(
        &written(Language::Rust, "client.rs"),
        &[
            "pub struct Opened<S> {",
            "pub struct Events<S, E> {",
            "fn header_(",
            "fn file_name_(",
            "fn unescaped_(",
        ],
        &["pub struct Download"],
    );
    holds(
        &written(Language::TypeScript, "client.ts"),
        &[
            "export interface Opened {",
            "function _opened(answer: Response): Opened {",
            "function _events<E>(answer: Response, name: string): Events<E> {",
            "function _fileName(",
            "    return _events<_types.Note>(_answer, \"Note\");\n  }\n",
        ],
        &["export interface Download", "function _download("],
    );
    let paths = php_paths(&contract);
    for path in ["Events.php", "Headers.php", "Opened.php", "Streams.php"] {
        assert!(paths.iter().any(|held| held == path), "{path}");
    }
    assert!(paths.iter().all(|held| held != "Download.php"));
    holds(
        &written(Language::Python, "client.py"),
        &[
            "class Streams(Transport, _typing.Protocol):",
            "class Opened:",
            "def _open(",
            "def _events(",
            "def _header(",
            "def _file_name(",
        ],
        &["class Download", "def _download("],
    );
}

#[test]
fn a_client_of_a_file_in_memory_alone_writes_no_stream() {
    let export =
        Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory);
    let contract = with(export);
    let written = |language, path| {
        let files = Client::new(language).files(&contract).unwrap();
        text(&files, path).to_owned()
    };
    holds(
        &written(Language::Rust, "client.rs"),
        &["pub struct Download {", "fn header_(", "fn file_name_("],
        &["Streams", "Opened", "pub struct Events"],
    );
    holds(
        &written(Language::TypeScript, "client.ts"),
        &[
            "export interface Download {",
            "async function _download(answer: Response): Promise<Download> {",
            "function _fileName(",
            "    return await _download(_answer);\n  }\n",
        ],
        &["Opened", "Events"],
    );
    let paths = php_paths(&contract);
    for path in ["Download.php", "Headers.php"] {
        assert!(paths.iter().any(|held| held == path), "{path}");
    }
    for path in ["Events.php", "Opened.php", "Streams.php"] {
        assert!(paths.iter().all(|held| held != path), "{path}");
    }
    holds(
        &written(Language::Php, "Client.php"),
        &[
            "        return new Download(Headers::fileName($_headers), Headers::of($_headers, 'content-type'), $_answer);\n    }\n",
        ],
        &["Opened", "Streams"],
    );
    holds(
        &written(Language::Php, "Headers.php"),
        &["$escapes = preg_match('/%(?![0-9A-Fa-f]{2})/', $extended[1] ?? '') !== 1;"],
        &[],
    );
    holds(
        &written(Language::Python, "client.py"),
        &[
            "class Download:",
            "def _download(",
            "def _file_name(",
            "    if quotes and charset.lower() == \"utf-8\" and escapes:\n",
        ],
        &["Streams", "Opened", "Events", "def _open("],
    );
    assert!(written(Language::Python, "__init__.py").ends_with(
        "from .client import ClientError as ClientError\nfrom .client import Download as Download\nfrom .client import Transport as Transport\n"
    ));
}

#[test]
fn a_client_of_a_streamed_file_alone_writes_no_download_and_no_events() {
    let download =
        Operation::get("download note", "/notes/{id}/download").answers_file(200, Held::Stream);
    let contract = with(download);
    let written = |language, path| {
        let files = Client::new(language).files(&contract).unwrap();
        text(&files, path).to_owned()
    };
    holds(
        &written(Language::Rust, "client.rs"),
        &[
            "pub trait Streams: Transport {",
            "pub struct Opened<S> {",
            "fn file_name_(",
        ],
        &["pub struct Download", "pub struct Events"],
    );
    holds(
        &written(Language::TypeScript, "client.ts"),
        &[
            "export interface Opened {",
            "function _fileName(",
            "    return _opened(_answer);\n  }\n",
        ],
        &["export interface Download", "function _download(", "Events"],
    );
    let paths = php_paths(&contract);
    for path in ["Headers.php", "Opened.php", "Streams.php"] {
        assert!(paths.iter().any(|held| held == path), "{path}");
    }
    for path in ["Download.php", "Events.php"] {
        assert!(paths.iter().all(|held| held != path), "{path}");
    }
    holds(
        &written(Language::Php, "Client.php"),
        &[
            "    public function downloadNote(string $id): Opened\n",
            "        return new Opened($_status, $_headers, $_body);\n    }\n",
        ],
        &["Events", "new Download("],
    );
    holds(
        &written(Language::Python, "client.py"),
        &["class Opened:", "def _open(", "def _file_name("],
        &["class Download", "def _download(", "Events"],
    );
}

/// What the PHP method of [`streaming`]'s stream holds after its target.
const PHP_STREAM: &str = r"        if (!$this->transport instanceof Streams) {
            throw new \LogicException('the transport does not stream an answer');
        }
        [$_status, $_headers, $_body] = $this->transport->open('GET', $_target, ['accept' => 'text/event-stream'], null);
        if ($_status < 200 || $_status > 299) {
            $_answer = is_string($_body) ? $_body : '';
            throw ClientError::refused($_status, $_answer, [Refusal::NotFollowed]);
        }
        return new Events(new Opened($_status, $_headers, $_body), static function (string $_data) use ($_status) {
            $_read = Json::read('\\Contract\\Types\\Note', $_data);
            if (!($_read instanceof \Contract\Types\Note)) {
                throw new ClientError($_status, $_data, 'the event is not of its type');
            }
            return $_read;
        });
    }
";

#[test]
fn php_reads_each_event_as_its_type_or_as_one_of_a_few() {
    let php = streaming_text(Language::Php, "Client.php");
    assert!(php.contains(PHP_STREAM), "{php}");
    let refusal = streaming_text(Language::Php, "Refusal.php");
    assert!(refusal.ends_with(
        "/** Each problem an operation of the service names, by its code. */\nenum Refusal: string\n{\n    case NotFollowed = 'NOT_FOLLOWED';\n}\n"
    ), "{refusal}");
    let either = Described::new(
        "Either",
        r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Pair"}], "$defs": {"Pair": {"anyOf": [{"$ref": "#/$defs/Shape"}, {"$ref": "#/$defs/Note"}]}}}"##,
    )
    .using(&Described::of::<Note>())
    .using(&Described::of::<Shape>());
    let follow = Operation::get("follow", "/events").streams_with(200, &either);
    let contract = Contract::new().with(follow).unwrap();
    let files = Client::new(Language::Php).files(&contract).unwrap();
    assert_eq!(unread(Language::Php, &files), Vec::<String>::new());
    holds(
        text(&files, "Client.php"),
        &[
            r"@return Events<\Contract\Types\Note|\Contract\Types\Shape>",
            r"$_read = Json::read('\\Contract\\Types\\Note|\\Contract\\Types\\Shape', $_data);",
            r"if (!($_read instanceof \Contract\Types\Note || $_read instanceof \Contract\Types\Shape)) {",
            "throw new \\LogicException('the transport does not stream an answer');",
        ],
        &["'the answer is not of its type'"],
    );
}
