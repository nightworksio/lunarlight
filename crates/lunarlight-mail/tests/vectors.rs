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
//! - `conversation/…`: a dialogue carried by `deliver` over a scripted
//!   connection, on fake time. `input` is a `dialogue/` case's, without
//!   `server`, and `{ "host", "port", "server" }`, `server` the other side
//!   of the connection as steps in order: `{ "says" }`, what one read is
//!   answered with, at once or once `at_ms` milliseconds have passed since
//!   the dial; `{ "hears" }`, the text written next, credentials as
//!   themselves; `{ "upgrades": true }`, TLS begun; `{ "ahead" }`, bytes
//!   received before TLS, which the connection refuses to secure over;
//!   `{ "silent": true }`, nothing ever again; `{ "closes": true }`; and
//!   `{ "breaks" }`, a read or write failing as the kind it names. It may
//!   have `dial`, `unreached` or `silent`, where no connection is made;
//!   and `waits`, `{ "greeting_ms", "command_ms", "mail_ms",
//!   "recipient_ms", "data_ms", "block_ms", "end_ms", "quit_ms",
//!   "at_most_ms" }`, each where it is set. `expect` is `{ "ok": {
//!   "transcript", "ended_ms", "last", "error", "stage", "code",
//!   "enhanced", "recipient", "unanswered", "perhaps_delivered",
//!   "cleartext", "finished" } }`: the dial (`open host:port tls` or
//!   `plain`), each text written (`C: …`, credentials redacted), `TLS` and
//!   `CLOSE`; how long it took; the outcome as a `dialogue/` case's, and
//!   how far the connection got where it failed; whether the dial allowed
//!   cleartext; and whether the script was kept to.
//!
//! - `vendors/request/<provider>/…`: `input` is `{ "provider", "message"
//!   }`, the provider `postmark`, `resend`, `mailgun`, `graph` or `ses` and
//!   the message as a `message/` case's input. It may have `credential`,
//!   which every provider but `ses` is given, `test-key` where it is left
//!   out; `base`; `domain`, Mailgun's, `mg.example.org` where it is left
//!   out; `user`, Microsoft Graph's, `/me` where it is left out; `agent`,
//!   the `User-Agent`; `most`; `stream`; `configuration_set`;
//!   `require_tls`; `tracking`; `tags`; `metadata`, pairs of a key and a
//!   value; and `idempotency_key`. `expect` is `{ "ok": { "method", "url",
//!   "headers", "body", "repeatable" } }`: each header as `Name: value`,
//!   credentials shown, the body as the JSON value it is where it is
//!   JSON and as text where it is not, and whether it may be sent again.
//!   A refusal names `count` and `most` where it is of a size. A message
//!   whose parts are refused, such as a mailbox's name, is refused by
//!   `mail`'s own kind, as a `message/` case is. An `agent` that cannot be
//!   written as one header is refused by the kind of `lunarlight-http`'s
//!   `HeaderError` and the byte it is at, `at`, as `http`'s
//!   `call/request/` vectors write one: the crate holds the request as one
//!   no client sends, and every other language refuses it as it is made.
//! - `vendors/answer/<provider>/…`: `input` is `{ "provider", "status",
//!   "headers", "body" }`, the headers as pairs and the body a text or
//!   `null`, one longer than a request reads. `expect` is `{ "ok": { "id" }
//!   }`, `null` where none is kept; a refusal names `status`, and `code`
//!   and `wait_ms` where it has them.
//!
//! An error is its kind, as `Kind::name` writes it, and for `vendors/` as
//! `vendors::Kind::name` does. `vendors/` is answered where the `vendors`
//! feature is on, as every test is run in CI.

#[cfg(test)]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use jiff::Timestamp;
    use std::time::Duration;

    use lunarlight_clock::Clock as _;
    use lunarlight_http::UnansweredKind;
    use lunarlight_mail::{
        Address, Attachment, Auth, Dialogue, Envelope, Error, Mailbox, Message, MessageId, Opening,
        Recipients, Replies, Stage, Step, Waits, address_field, date, deliver, quoted_printable,
        stuffed, unstructured_field,
    };
    use lunarlight_secret::Secret;
    use lunarlight_socket::Dial;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeClock, FakeTimer, ScriptedDialer, ScriptedStream};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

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

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Conversation {
        hello: String,
        opening: String,
        host: String,
        port: u16,
        auth: Option<Credentials>,
        #[serde(default)]
        cleartext: bool,
        envelope: Option<Enveloped>,
        message: Option<String>,
        dial: Option<String>,
        #[serde(default)]
        waits: Timing,
        server: Vec<Line>,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Timing {
        #[serde(rename = "greeting_ms")]
        greeting: Option<u64>,
        #[serde(rename = "command_ms")]
        command: Option<u64>,
        #[serde(rename = "mail_ms")]
        mail: Option<u64>,
        #[serde(rename = "recipient_ms")]
        recipient: Option<u64>,
        #[serde(rename = "data_ms")]
        data: Option<u64>,
        #[serde(rename = "block_ms")]
        block: Option<u64>,
        #[serde(rename = "end_ms")]
        end: Option<u64>,
        #[serde(rename = "quit_ms")]
        quit: Option<u64>,
        #[serde(rename = "at_most_ms")]
        at_most: Option<u64>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Line {
        says: Option<String>,
        at_ms: Option<u64>,
        hears: Option<String>,
        ahead: Option<String>,
        #[serde(default)]
        upgrades: bool,
        #[serde(default)]
        silent: bool,
        #[serde(default)]
        closes: bool,
        breaks: Option<String>,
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
        let most = input.most.unwrap_or(usize::MAX);
        let written = letter(input)?.written(most)?;
        Ok(json!({
            "message": written.text(),
            "sender": written.envelope().from().to_string(),
            "recipients": written.envelope().to().iter().map(ToString::to_string).collect::<Vec<_>>(),
        }))
    }

    /// The message a `message/` case's input describes, not yet written.
    fn letter(input: Letter) -> Result<Message, Error> {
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
        Ok(message)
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

    /// The dialogue greeting as `hello` over a connection opened as
    /// `opening`, sending `message` in `envelope` where it is given one,
    /// signing in as `credentials` say and in the clear where `cleartext`.
    fn session(
        hello: &str,
        opening: Opening,
        errand: (Option<Enveloped>, Option<String>),
        credentials: Option<Credentials>,
        cleartext: bool,
    ) -> Result<Dialogue, Error> {
        let mut dialogue = match errand {
            (Some(envelope), Some(message)) => {
                let to = envelope
                    .to
                    .iter()
                    .map(|to| Address::parse_utf8(to))
                    .collect::<Result<_, _>>()?;
                let envelope = Envelope::new(Address::parse_utf8(&envelope.from)?, to)?;
                Dialogue::sending(hello, opening, envelope, &message)?
            }
            (None, None) => Dialogue::probing(hello, opening)?,
            _ => panic!("a dialogue case has `envelope` and `message`, or neither"),
        };
        if let Some(credentials) = credentials {
            dialogue = dialogue.signing_in(auth(credentials)?);
        }
        if cleartext {
            dialogue = dialogue.cleartext_allowed();
        }
        Ok(dialogue)
    }

    fn dialogue(input: Json) -> Answer {
        let input: Session = parsed(input);
        let errand = (input.envelope, input.message);
        let opening = opening(&input.opening);
        let mut dialogue = session(&input.hello, opening, errand, input.auth, input.cleartext)?;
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

    fn unanswered(name: &str) -> UnansweredKind {
        UnansweredKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap_or_else(|| panic!("no kind {name}"))
    }

    /// The other side of a connection, as `lines` script it, on `timer`.
    fn script(lines: Vec<Line>, timer: &FakeTimer) -> ScriptedStream {
        lines
            .into_iter()
            .fold(ScriptedStream::default(), |stream, line| match line {
                Line {
                    says: Some(says),
                    at_ms: Some(at),
                    ..
                } => stream.answers_at(says, Duration::from_millis(at), timer),
                Line {
                    says: Some(says), ..
                } => stream.answers(says),
                Line {
                    hears: Some(hears), ..
                } => stream.expects(&hears),
                Line {
                    ahead: Some(ahead), ..
                } => stream.ahead(ahead),
                Line {
                    breaks: Some(kind), ..
                } => stream.breaks(unanswered(&kind)),
                Line { upgrades: true, .. } => stream.upgrades(),
                Line { silent: true, .. } => stream.silent(),
                Line { closes: true, .. } => stream.closes(),
                _ => panic!(
                    "a step of a server says, hears, upgrades, is ahead, silent, closes or breaks"
                ),
            })
    }

    fn waits(timing: &Timing) -> Waits {
        let set = |waits: Waits, ms: Option<u64>, by: fn(Waits, Duration) -> Waits| {
            ms.map_or(waits, |ms| by(waits, Duration::from_millis(ms)))
        };
        let waits = set(Waits::new(), timing.greeting, Waits::greeting);
        let waits = set(waits, timing.command, Waits::command);
        let waits = set(waits, timing.mail, Waits::mail);
        let waits = set(waits, timing.recipient, Waits::recipient);
        let waits = set(waits, timing.data, Waits::data);
        let waits = set(waits, timing.block, Waits::block);
        let waits = set(waits, timing.end, Waits::end);
        let waits = set(waits, timing.quit, Waits::quit);
        set(waits, timing.at_most, Waits::at_most)
    }

    fn conversation(input: Json) -> Answer {
        let input: Conversation = parsed(input);
        let errand = (input.envelope, input.message);
        let opening = opening(&input.opening);
        let dialogue = session(&input.hello, opening, errand, input.auth, input.cleartext)?;
        let clock = FakeClock::default();
        let timer = FakeTimer::new(&clock);
        let dial = match opening {
            Opening::Tls => Dial::tls(&input.host, input.port),
            _ => Dial::plain(&input.host, input.port),
        }
        .unwrap();
        let dialer = ScriptedDialer::default();
        let dialer = match input.dial.as_deref() {
            None => dialer.opening(&dial, script(input.server, &timer)),
            Some("unreached") => dialer.unreached(&dial),
            Some("silent") => dialer.silent(&dial),
            Some(other) => panic!("no dial {other}"),
        };
        let waits = waits(&input.waits);
        let work = deliver(
            &dialer,
            &input.host,
            input.port,
            dialogue,
            waits,
            &clock,
            &timer,
        );
        let outcome = timer.ran(work).expect("a delivery ends");
        let took = clock.now().duration_since(jiff::Timestamp::UNIX_EPOCH);
        let (last, error) = match outcome {
            Ok(reply) => (Some(reply.code()), None),
            Err(error) => (None, Some(error)),
        };
        Ok(json!({
            "transcript": dialer.transcript(),
            "ended_ms": took.as_millis(),
            "last": last,
            "error": error.as_ref().map(Error::kind),
            "stage": error.as_ref().and_then(Error::stage).map(Stage::name),
            "code": error.as_ref().and_then(Error::code),
            "enhanced": error.as_ref().and_then(Error::enhanced),
            "recipient": error.as_ref().and_then(Error::recipient),
            "unanswered": error.as_ref().and_then(Error::unanswered).map(UnansweredKind::name),
            "perhaps_delivered": error.as_ref().is_some_and(Error::perhaps_delivered),
            "cleartext": dialer.dialed().first().map(Dial::allows_cleartext),
            "finished": dialer.finish().is_ok(),
        }))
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
        #[cfg(feature = "vendors")]
        if case.starts_with("vendors/") {
            return vendors::answer(case, input);
        }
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
            Some("conversation") => conversation(input),
            _ => panic!("{case}: no such kind of case"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The cases of `vendors/`: a provider's request, and its answer read.
    #[cfg(feature = "vendors")]
    mod vendors {
        use lunarlight_http::{HeaderError, Headers, IdempotencyKey, Response};
        use lunarlight_mail::vendors::{Api, Error, Extras};
        use lunarlight_secret::Secret;
        use serde::Deserialize;
        use serde_json::{Value as Json, json};

        use lunarlight_mail::Message;

        use super::{letter, parsed};

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Asked {
            provider: String,
            credential: Option<String>,
            base: Option<String>,
            domain: Option<String>,
            user: Option<String>,
            agent: Option<String>,
            most: Option<usize>,
            stream: Option<String>,
            configuration_set: Option<String>,
            #[serde(default)]
            require_tls: bool,
            tracking: Option<bool>,
            message: Json,
            #[serde(default)]
            tags: Vec<String>,
            #[serde(default)]
            metadata: Vec<(String, String)>,
            idempotency_key: Option<String>,
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Answered {
            provider: String,
            status: u16,
            headers: Vec<(String, String)>,
            body: Option<String>,
        }

        /// Why a request case is refused: by the crate, or for a header of
        /// the request it made that no client sends.
        enum Refused {
            Mail(Error),
            Header(HeaderError),
        }

        impl From<Error> for Refused {
            fn from(error: Error) -> Self {
                Self::Mail(error)
            }
        }

        /// The API of `provider`, with the options a request case may set.
        fn api(
            provider: &str,
            credential: Option<&str>,
            domain: Option<&str>,
            user: Option<&str>,
        ) -> Result<Api, Error> {
            let key = || Secret::named("CREDENTIAL", credential.unwrap_or("test-key").to_owned());
            match provider {
                "postmark" => Api::postmark(key()),
                "resend" => Api::resend(key()),
                "mailgun" => Api::mailgun(domain.unwrap_or("mg.example.org"), &key()),
                "graph" => match user {
                    Some(user) => Api::graph(user, key()),
                    None => Api::graph_me(key()),
                },
                "ses" => Api::ses("https://email.us-east-1.amazonaws.com"),
                other => panic!("no provider {other}"),
            }
        }

        fn request(input: &Asked, message: &Message) -> Result<Json, Refused> {
            let mut api = api(
                &input.provider,
                input.credential.as_deref(),
                input.domain.as_deref(),
                input.user.as_deref(),
            )?;
            if let Some(base) = &input.base {
                api = api.at(base)?;
            }
            if let Some(agent) = &input.agent {
                api = api.identified(agent);
            }
            if let Some(most) = input.most {
                api = api.most(most);
            }
            if let Some(stream) = &input.stream {
                api = api.stream(stream);
            }
            if let Some(set) = &input.configuration_set {
                api = api.configuration_set(set);
            }
            if input.require_tls {
                api = api.requiring_tls();
            }
            if let Some(on) = input.tracking {
                api = api.tracking(on);
            }
            let mut extras = Extras::new();
            for tag in &input.tags {
                extras = extras.tag(tag);
            }
            for (key, value) in &input.metadata {
                extras = extras.metadata(key, value);
            }
            if let Some(key) = &input.idempotency_key {
                extras = extras.idempotent(&IdempotencyKey::new(key).unwrap());
            }
            let request = api.request(message, &extras)?;
            if let Some(fault) = request.headers.unsendable() {
                return Err(Refused::Header(fault));
            }
            let headers: Vec<String> = request
                .headers
                .iter()
                .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
                .collect();
            let json = request
                .headers
                .get("content-type")
                .is_some_and(|kind| kind.expose().as_str() == "application/json");
            let body = if json {
                serde_json::from_slice(&request.body).unwrap()
            } else {
                json!(String::from_utf8(request.body.clone()).unwrap())
            };
            Ok(json!({
                "method": request.method.as_str(),
                "url": request.url.expose().as_str(),
                "headers": headers,
                "body": body,
                "repeatable": request.repeatable,
            }))
        }

        fn read(input: Json) -> Result<Json, Error> {
            let input: Answered = parsed(input);
            let response = Response {
                status: input.status,
                headers: Headers::received(input.headers),
                body: input.body.map(String::into_bytes),
            };
            let sent = api(&input.provider, None, None, None)?.read(&response)?;
            Ok(json!({ "id": sent.id() }))
        }

        /// An error as a vector expects it: its kind, and the places it
        /// names.
        fn refused(error: &Error) -> Json {
            let mut expected = json!({ "error": error.kind() });
            if let Some(status) = error.status() {
                expected["status"] = json!(status);
            }
            if let Some(code) = error.code() {
                expected["code"] = json!(code);
            }
            if let Some(wait) = error.retry_after() {
                expected["wait_ms"] = json!(u64::try_from(wait.as_millis()).unwrap());
            }
            if let Some((count, most)) = error.sizes() {
                expected["count"] = json!(count);
                expected["most"] = json!(most);
            }
            expected
        }

        pub(super) fn answer(case: &str, input: Json) -> Json {
            let answer = match case.split('/').nth(1) {
                Some("request") => {
                    let mut asked: Asked = parsed(input);
                    // A message whose parts are refused is no request: its own
                    // kind is the answer, as a `message/` case's is.
                    match letter(parsed(asked.message.take())) {
                        Ok(message) => request(&asked, &message),
                        Err(refused) => return json!({ "error": refused.kind() }),
                    }
                }
                Some("answer") => read(input).map_err(Refused::Mail),
                _ => panic!("{case}: no such kind of case"),
            };
            match answer {
                Ok(answer) => json!({ "ok": answer }),
                Err(Refused::Mail(error)) => refused(&error),
                Err(Refused::Header(fault)) => json!({ "error": fault.kind(), "at": fault.at() }),
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/mail"),
            "mail",
            |case, text| {
                (cfg!(feature = "vendors") || !case.starts_with("vendors/")).then_some(text)
            },
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
