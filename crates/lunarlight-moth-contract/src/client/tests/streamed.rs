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
