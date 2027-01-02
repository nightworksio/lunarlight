# @nightworksio/lunarlight-mail

Mail as values: a message written as RFC 5322 writes one, with its
addresses, encoded words, folding, an HTML alternative, attachments and
inline parts, and an SMTP dialogue (RFC 5321) that hands out the bytes to
send and reads the bytes received, so it runs over any stream and against
a recording.

It answers as the Rust crate `lunarlight-mail` does, and the shared vectors
in `vectors/mail` hold both to that. It runs in Node, in a browser and in a
Cloudflare Worker.

```ts
import {
    Attachment,
    Dialogue,
    Mailbox,
    Message,
    MessageId,
    Recipients,
} from '@nightworksio/lunarlight-mail';

const written = Message.of(
    Mailbox.parse('Releases <releases@example.org>'),
    Recipients.of([Mailbox.parse('ops@example.org')]),
    MessageId.of('1a2b3c', 'example.org'),
    new Date(),
)
    .subject('Version 2.0 is out')
    .text('Read all about it.')
    .attach(Attachment.of('notes.pdf', 'application/pdf', pdf))
    .written(256 * 1024);

const dialogue = Dialogue.sending('client.example.org', 'tls', written.envelope, written.text);
let step = dialogue.receive(await read());
// Write each `send` step's `step.line.expose()`, hand each reply to `receive`,
// until `quit`.
```

- `Address` and `Mailbox` read what a person types: a dot-atom local part,
  in ASCII or, for SMTPUTF8, beyond it, and a domain of host-name labels.
  No address holds a space, comma, quote, bracket or control character, and
  no name holds what ends a line or a quoted string. Such a domain alone,
  as a configuration names an SMTP server's host or the domain mail is
  sent as, is told by `isHostName` of `@nightworksio/lunarlight-bytes`.
- `Message` writes its date, sender, recipients, subject, plain text, an
  HTML alternative in the quoted-printable encoding, its `MessageId`, what
  it replies to, fields of the caller's own, and `Attachment`s: each with
  its media type, its name as RFC 2231 writes it (and RFC 2047 where
  clients read it nowhere else), and its bytes in base64. An inline part,
  `attachment.inline('logo@example.org')`, is one the HTML shows as
  `<img src="cid:logo@example.org">` (its `url()`): it stands beside the
  HTML in a `multipart/related` part inside the alternatives, so a reader
  of the plain text lists none of them, and the attachments follow the
  text in a `multipart/mixed` one. `written(most)` refuses a message over
  its bound before its attachments are encoded.
  `unstructuredField`, `addressField`, `quotedPrintable`, `date` and
  `stuffed` write one part alone.
- `Dialogue` is one SMTP session: `EHLO`, STARTTLS as a step the caller
  performs, `AUTH` by `Auth` (`PLAIN`, `LOGIN` or `XOAUTH2`), `MAIL FROM`,
  `RCPT TO` and `DATA`. `Replies` reads a server's replies from its bytes.
  A password and a token are `Secret`s, and every line that carries one
  holds it as a secret.
- A `MailError` has the `kind` it has in every language, with the stage of
  the dialogue, the server's codes and a recipient's place where they are
  part of it, and never the server's words, which may repeat what the
  client said.

The entry `@nightworksio/lunarlight-mail/vendors` hands a message to a mail
provider's HTTP API, for a Worker that cannot open the connection SMTP
needs, as the crate's `vendors` feature does:

```ts
import { Api } from '@nightworksio/lunarlight-mail/vendors';

const api = Api.postmark(Secret.named('POSTMARK_TOKEN', token));
const request = api.request(message, { tags: ['release'] });
const sent = api.read(await send(request));
// `sent.id` is Postmark's id for the message.
```

- `Api.postmark` and `Api.resend` send the message's parts as JSON;
  `Api.mailgun` sends it whole as a file of a form; `Api.graph` and
  `Api.graphMe` send it whole in base64 with the caller's OAuth token;
  `Api.gmail` and `Api.gmailMe` send it whole as Gmail's upload, with the
  user's OAuth token, into a thread where `thread` names one; and `Api.ses` writes Amazon SES's `SendEmail` with
  the message whole, for the caller to sign with SigV4. Each credential is a `Secret`, and no request
  or API shows one.
- What a provider cannot carry is refused before anything is sent: an
  address beyond ASCII where it does not say it takes one, more recipients
  or bytes than it takes, blind copies that a provider reading the
  message's fields alone would never see, a tag or an option it does not
  take.
- `read` gives the provider's id for the message, where it gives one, and
  the thread Gmail filed it in, or
  throws a `VendorError` whose `kind` tells a rejected recipient, a rate
  limit with the wait asked for, a message too large, a credential
  refused, a provider that is down and any other refusal apart, with the
  provider's own code and an excerpt of what it said, withheld, in its
  `answer`: what it `answered` is named so in every client.
- Resend writes each message's `Message-ID` itself:
  `messageIdRequest(sent.id)` asks it for that field, and
  `readMessageId(answer)` reads it as a `MessageId`, or `undefined` where
  it names none yet, so the next message replies to it.
- `inTurn(apis, message)` sends through a list of providers in turn: each
  `Waiting` step holds the request for the next provider that can carry
  the message, and takes its answer (`answered`) or how far it got
  without one (`unanswered`). A provider is passed over where it refuses
  for a reason another may not share or leaves the request unanswered; a
  refused recipient ends the turn, and so does a request that may have
  been taken where the turn is `atMostOnce`. The `Outcome` keeps each
  refusal in turn, and `perhapsSent` names each provider that may have
  sent the message without saying so.

Lengths are in bytes of UTF-8, as the Rust crate counts them, and a text
holding half a character is read with U+FFFD in its place.

Nothing here opens a connection: the caller opens a stream to the server's
host and port (`port(opening)`), TLS from the first byte or begun in place
when the dialogue asks, with the server's certificate checked for its host.

This package is TypeScript alone, with no wasm module: writing a message is
string work, and a dialogue waits on the network, so the module would add
its size and its loading to every bundle for no gain.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
