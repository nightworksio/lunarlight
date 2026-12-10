# nightworksio/lunarlight-mail

Mail as values: a message written as RFC 5322 writes one, with its
addresses, encoded words, folding, an HTML alternative, attachments and
inline parts, and an SMTP dialogue (RFC 5321) that hands out the bytes to
send and reads the bytes received, so it runs over any stream and against
a recording. It writes what the Rust crate `lunarlight-mail` writes, and
the shared vectors in `vectors/mail` hold both to that. PHP 8.4,
`nightworksio/lunarlight-bytes` and `nightworksio/lunarlight-secret`.

```php
use Lunarlight\Mail\Attachment;
use Lunarlight\Mail\Dialogue;
use Lunarlight\Mail\Mailbox;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Next;
use Lunarlight\Mail\Opening;
use Lunarlight\Mail\Recipients;

$written = Message::of(
    Mailbox::parse('Releases <releases@example.org>'),
    Recipients::of([Mailbox::parse('ops@example.org')]),
    MessageId::of('1a2b3c', 'example.org'),
    new DateTimeImmutable(),
)
    ->subject('Version 2.0 is out')
    ->text('Read all about it.')
    ->attach(Attachment::of('notes.pdf', 'application/pdf', $pdf))
    ->written(256 * 1024);

$dialogue = Dialogue::sending('client.example.org', Opening::Tls, $written->envelope, $written->text());
$step = $dialogue->receive(fread($stream, 4096));
// Write each `Next::Send` step's `$step->line->expose()`, hand each reply to
// `receive`, until `Next::Quit`.
```

- `Address` and `Mailbox` read what a person types: a dot-atom local part,
  in ASCII or, for SMTPUTF8, beyond it, and a domain of host-name labels.
  No address holds a space, comma, quote, bracket or control character, and
  no name holds what ends a line or a quoted string.
- `Message` writes its date, sender, recipients, subject, plain text, an
  HTML alternative in the quoted-printable encoding, its `MessageId`, what
  it replies to, fields of the caller's own, and `Attachment`s: each with
  its media type, its name as RFC 2231 writes it (and RFC 2047 where
  clients read it nowhere else), and its bytes in base64. An inline part,
  `$attachment->inline('logo@example.org')`, is one the HTML shows as
  `<img src="cid:logo@example.org">` (its `url()`): it stands beside the
  HTML in a `multipart/related` part inside the alternatives, so a reader
  of the plain text lists none of them, and the attachments follow the
  text in a `multipart/mixed` one. `written(most)` refuses a message over
  its bound before its attachments are encoded.
  `Mail` writes one part alone: a field, the quoted-printable encoding, a
  date, a message as `DATA` carries it.
- `Dialogue` is one SMTP session: `EHLO`, STARTTLS as a step the caller
  performs, `AUTH` by `Auth` (`PLAIN`, `LOGIN` or `XOAUTH2`), `MAIL FROM`,
  `RCPT TO` and `DATA`. `Replies` reads a server's replies from its bytes.
  A password and a token are `Secret`s, and every line that carries one
  holds it as a secret.
- A `MailError` has the `kind` it has in every language, with the stage of
  the dialogue, the server's codes and a recipient's place where they are
  part of it, and never the server's words, which may repeat what the
  client said.

Text that is not UTF-8 is read with each piece that is none replaced by
U+FFFD, as Rust reads such bytes. Nothing here opens a connection: the
caller opens a stream to the server's host and port (`Opening::port()`),
TLS from the first byte or begun in place when the dialogue asks, with the
server's certificate checked for its host. This package is PHP alone: the
extension does not carry mail, as writing a message is string work that
PHP's own functions do at the speed of C, and a dialogue waits on the
network.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
