//! The shared vectors of `vectors/mail/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. A case named after an RFC
//! and its section, such as `mailbox/rfc5322-a-1-1`, holds that section's
//! example.
//!
//! - `address/…`: `input` is `{ "text" }`, and may have `utf8`, whether a
//!   local part beyond ASCII is read, as SMTPUTF8 writes one. `expect` is
//!   `{ "ok": { "local", "domain", "ascii" } }`.
//! - `mailbox/…`: `input` is `{ "text" }`, and may have `utf8`. `expect` is
//!   `{ "ok": { "name", "address", "written" } }`, `name` `null` where it
//!   has none, and `written` the mailbox as a person writes it.
//! - `message-id/…`: `input` is `{ "text" }`. `expect` is `{ "ok": { "id" }
//!   }`, the id between its angle brackets.
//! - `header/…`: `input` is `{ "name" }` and either `text`, written as
//!   unstructured text, or `mailboxes`, a list of mailboxes read with
//!   `utf8`. `expect` is `{ "ok": { "field" } }`, the field as written,
//!   folded and ended by its CRLF.
//! - `body/…`: `input` is `{ "text" }`. `expect` is `{ "ok": { "encoded" }
//!   }`, the text in the quoted-printable encoding.
//! - `date/…`: `input` is `{ "time" }`, RFC 3339. `expect` is `{ "ok": {
//!   "date" } }`, as RFC 5322 §3.3 writes it, in UTC.
//! - `message/…`: `input` is `{ "from", "to", "id", "date" }` and may have
//!   `cc`, `bcc`, `reply_to`, `subject`, `text`, `html`, `in_reply_to`
//!   with `references`, `fields` (pairs of a name and a value),
//!   `bcc_written`, `attachments`, each as an `attachment/` case's input,
//!   and `most`. Mailboxes are read with `utf8`. `expect` is `{ "ok": {
//!   "message", "sender", "recipients" } }`: the message, and its
//!   envelope's addresses.
//! - `attachment/…`: `input` is `{ "filename", "type", "content_base64" }`,
//!   its bytes in base64, and may have `content_id`, which makes it an
//!   inline part. `expect` is `{ "ok": { "part" } }`, the part as written:
//!   its fields, a blank line and its bytes in base64, and for an inline
//!   part `url` too, the `cid:` URL the HTML shows it by.
//! - `stuffing/…`: `input` is `{ "message" }`. `expect` is `{ "ok": {
//!   "data" } }`, what `DATA` carries, its closing `.` line included.
//! - `reply/…`: `input` is `{ "received" }`, the bytes a server sent as
//!   pieces of text, each taken before every whole reply it completes is
//!   read. `expect` is `{ "ok": { "replies", "pending" } }`, each reply `{
//!   "code", "enhanced", "lines" }`, and whether bytes of no whole reply are
//!   left.
//! - `dialogue/…`: `input` is `{ "hello", "opening", "server" }`, the
//!   opening `tls`, `starttls` or `plain` and the server's pieces of text,
//!   each handed over after the client spoke. It may have `auth`, `{
//!   "mechanism", "username", "password" }` with the mechanism `plain`,
//!   `login` or `xoauth2` and the password a token for `xoauth2`;
//!   `cleartext`, whether a credential may be sent in the clear; and
//!   `envelope`, `{ "from", "to" }` with `message`, the message to send,
//!   where there is none the session signing in alone. `expect` is `{
//!   "ok": { "said", "ended", "last", "error", "stage", "code",
//!   "enhanced", "recipient" } }`: each line the client wrote, with
//!   credentials, and `[tls]` where TLS began; `quit` where it ends by
//!   saying `QUIT`, `closed` where it closes without a word; the code of
//!   the last reply where it ended with what was asked done; and where it
//!   did not, the error's kind, stage, the server's codes and the
//!   recipient's place, each `null` where the error has none.
//!
//! An error is its kind, as `Kind::name` writes it.

#[cfg(test)]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use jiff::Timestamp;
    use lunarlight_mail::{
        Address, Attachment, Auth, Dialogue, Envelope, Error, Mailbox, Message, MessageId, Opening,
        Recipients, Replies, Stage, Step, address_field, date, quoted_printable, stuffed,
        unstructured_field,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
        #[serde(default)]
        utf8: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Header {
        name: String,
        text: Option<String>,
        mailboxes: Option<Vec<String>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Dated {
        time: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Letter {
        from: String,
        to: Vec<String>,
        #[serde(default)]
        cc: Vec<String>,
        #[serde(default)]
        bcc: Vec<String>,
        reply_to: Option<String>,
        subject: Option<String>,
        text: Option<String>,
        html: Option<String>,
        id: String,
        date: String,
        in_reply_to: Option<String>,
        #[serde(default)]
        references: Vec<String>,
        #[serde(default)]
        fields: Vec<(String, String)>,
        #[serde(default)]
        bcc_written: bool,
        #[serde(default)]
        attachments: Vec<Attached>,
        most: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Attached {
        filename: String,
        #[serde(rename = "type")]
        media_type: String,
        content_base64: String,
        content_id: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Stuffing {
        message: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Received {
        received: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Session {
        hello: String,
        opening: String,
        server: Vec<String>,
        auth: Option<Credentials>,
        #[serde(default)]
        cleartext: bool,
        envelope: Option<Enveloped>,
        message: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Credentials {
        mechanism: String,
        username: String,
        password: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Enveloped {
        from: String,
        to: Vec<String>,
    }

    type Answer = Result<Json, Error>;

    fn parsed<T: for<'de> Deserialize<'de>>(input: Json) -> T {
        serde_json::from_value(input).unwrap()
    }

    fn address(input: Json) -> Answer {
        let input: Text = parsed(input);
        let address = if input.utf8 {
            Address::parse_utf8(&input.text)
        } else {
            Address::parse(&input.text)
        }?;
        Ok(json!({
            "local": address.local(),
            "domain": address.domain(),
            "ascii": address.is_ascii(),
        }))
    }

    fn read_mailbox(text: &str, utf8: bool) -> Result<Mailbox, Error> {
        if utf8 {
            Mailbox::parse_utf8(text)
        } else {
            Mailbox::parse(text)
        }
    }

    fn mailbox(input: Json) -> Answer {
        let input: Text = parsed(input);
        let mailbox = read_mailbox(&input.text, input.utf8)?;
        Ok(json!({
            "name": mailbox.name(),
            "address": mailbox.address().to_string(),
            "written": mailbox.written(),
        }))
    }

    fn message_id(input: Json) -> Answer {
        let input: Text = parsed(input);
        Ok(json!({ "id": MessageId::parse(&input.text)?.to_string() }))
    }

    fn mailboxes(texts: &[String]) -> Result<Vec<Mailbox>, Error> {
        texts.iter().map(|text| Mailbox::parse_utf8(text)).collect()
    }

    fn header(input: Json) -> Answer {
        let input: Header = parsed(input);
        let field = match (input.text, input.mailboxes) {
            (Some(text), None) => unstructured_field(&input.name, &text)?,
            (None, Some(listed)) => address_field(&input.name, &mailboxes(&listed)?)?,
            _ => panic!("a header case has `text` or `mailboxes`"),
        };
        Ok(json!({ "field": field }))
    }

    fn body(input: Json) -> Json {
        let input: Text = parsed(input);
        json!({ "encoded": quoted_printable(&input.text) })
    }

    fn time(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn dated(input: Json) -> Json {
        let input: Dated = parsed(input);
        json!({ "date": date(time(&input.time)) })
    }

    fn message(input: Json) -> Answer {
        let input: Letter = parsed(input);
        let recipients = Recipients::new(
            mailboxes(&input.to)?,
            mailboxes(&input.cc)?,
            mailboxes(&input.bcc)?,
        )?;
        let mut message = Message::new(
            Mailbox::parse_utf8(&input.from)?,
            recipients,
            MessageId::parse(&input.id)?,
            time(&input.date),
        );
        if let Some(reply_to) = input.reply_to {
            message = message.reply_to(Mailbox::parse_utf8(&reply_to)?);
        }
        if let Some(subject) = input.subject {
            message = message.subject(&subject);
        }
        if let Some(text) = input.text {
            message = message.text(&text);
        }
        if let Some(html) = input.html {
            message = message.html(&html);
        }
        if let Some(parent) = input.in_reply_to {
            let earlier = input
                .references
                .iter()
                .map(|id| MessageId::parse(id))
                .collect::<Result<_, _>>()?;
            message = message.in_reply_to(MessageId::parse(&parent)?, earlier);
        }
        for (name, value) in input.fields {
            message = message.field(&name, &value)?;
        }
        if input.bcc_written {
            message = message.bcc_written();
        }
        for attached in input.attachments {
            message = message.attach(attachment_of(attached)?)?;
        }
        let written = message.written(input.most.unwrap_or(usize::MAX))?;
        Ok(json!({
            "message": written.text(),
            "sender": written.envelope().from().to_string(),
            "recipients": written.envelope().to().iter().map(ToString::to_string).collect::<Vec<_>>(),
        }))
    }

    fn attachment_of(attached: Attached) -> Result<Attachment, Error> {
        let content = STANDARD.decode(attached.content_base64).unwrap();
        let attachment = Attachment::new(&attached.filename, &attached.media_type, content)?;
        match attached.content_id {
            Some(id) => attachment.inline(&id),
            None => Ok(attachment),
        }
    }

    fn attachment(input: Json) -> Answer {
        let attachment = attachment_of(parsed(input))?;
        Ok(match attachment.url() {
            Some(url) => json!({ "part": attachment.part(), "url": url }),
            None => json!({ "part": attachment.part() }),
        })
    }

    fn stuffing(input: Json) -> Answer {
        let input: Stuffing = parsed(input);
        Ok(json!({ "data": stuffed(&input.message)? }))
    }

    fn reply(input: Json) -> Answer {
        let input: Received = parsed(input);
        let mut replies = Replies::default();
        let mut read = Vec::new();
        for piece in input.received {
            replies.take(piece.as_bytes());
            while let Some(reply) = replies.reply()? {
                read.push(json!({
                    "code": reply.code(),
                    "enhanced": reply.enhanced(),
                    "lines": reply.lines(),
                }));
            }
        }
        Ok(json!({ "replies": read, "pending": replies.pending() }))
    }

    fn opening(name: &str) -> Opening {
        match name {
            "tls" => Opening::Tls,
            "starttls" => Opening::StartTls,
            "plain" => Opening::Plain,
            other => panic!("no opening {other}"),
        }
    }

    fn auth(credentials: Credentials) -> Result<Auth, Error> {
        let password = Secret::named("PASSWORD", credentials.password);
        match credentials.mechanism.as_str() {
            "plain" => Auth::plain(&credentials.username, password),
            "login" => Auth::login(&credentials.username, password),
            "xoauth2" => Auth::xoauth2(&credentials.username, password),
            other => panic!("no mechanism {other}"),
        }
    }

    fn dialogue(input: Json) -> Answer {
        let input: Session = parsed(input);
        let opening = opening(&input.opening);
        let mut dialogue = match (input.envelope, input.message) {
            (Some(envelope), Some(message)) => {
                let to = envelope
                    .to
                    .iter()
                    .map(|to| Address::parse_utf8(to))
                    .collect::<Result<_, _>>()?;
                let envelope = Envelope::new(Address::parse_utf8(&envelope.from)?, to)?;
                Dialogue::sending(&input.hello, opening, envelope, &message)?
            }
            (None, None) => Dialogue::probing(&input.hello, opening)?,
            _ => panic!("a dialogue case has `envelope` and `message`, or neither"),
        };
        if let Some(credentials) = input.auth {
            dialogue = dialogue.signing_in(auth(credentials)?);
        }
        if input.cleartext {
            dialogue = dialogue.cleartext_allowed();
        }
        let mut said = Vec::new();
        for piece in input.server {
            let mut step = match dialogue.receive(piece.as_bytes()) {
                Ok(step) => step,
                Err(error) => return Ok(ended(&said, "closed", Err(error))),
            };
            loop {
                match step {
                    Step::Receive => break,
                    Step::Send(line) => {
                        said.push(line.expose().as_str().to_owned());
                        break;
                    }
                    Step::StartTls => {
                        said.push("[tls]".to_owned());
                        step = dialogue.secured()?;
                    }
                    Step::Quit(outcome) => {
                        return Ok(ended(&said, "quit", outcome.map(|reply| reply.code())));
                    }
                    _ => panic!("a step the runner does not know"),
                }
            }
        }
        panic!("the server closed the connection before the session ended: {said:?}");
    }

    fn ended(said: &[String], how: &str, outcome: Result<u16, Error>) -> Json {
        let (last, error) = match outcome {
            Ok(code) => (Some(code), None),
            Err(error) => (None, Some(error)),
        };
        json!({
            "said": said,
            "ended": how,
            "last": last,
            "error": error.as_ref().map(Error::kind),
            "stage": error.as_ref().and_then(Error::stage).map(Stage::name),
            "code": error.as_ref().and_then(Error::code),
            "enhanced": error.as_ref().and_then(Error::enhanced),
            "recipient": error.as_ref().and_then(Error::recipient),
        })
    }

    fn answer(case: &str, input: Json) -> Json {
        let answer = match case.split('/').next() {
            Some("address") => address(input),
            Some("mailbox") => mailbox(input),
            Some("message-id") => message_id(input),
            Some("header") => header(input),
            Some("body") => Ok(body(input)),
            Some("date") => Ok(dated(input)),
            Some("message") => message(input),
            Some("attachment") => attachment(input),
            Some("stuffing") => stuffing(input),
            Some("reply") => reply(input),
            Some("dialogue") => dialogue(input),
            _ => panic!("{case}: no such kind of case"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = lunarlight_testkit::vectors::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vectors/mail"
        ))
        .unwrap()
        .into_iter()
        .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "mail");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
