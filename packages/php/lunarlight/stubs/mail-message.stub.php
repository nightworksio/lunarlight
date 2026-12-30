<?php

// The classes ext-lunarlight registers for `mail` under `Lunarlight\Mail\` that make a message: whom
// it goes to, whom it is sent from and to as SMTP says it, the files it carries, the message to write
// and the message as written. Why one is refused is in `mail.stub.php`. What a message says, an
// attachment's bytes among it, leaves through methods alone. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Mail {
    use DateTimeInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Whom a message goes to: `to` and `cc` written in its header, `bcc` in its envelope alone. */
    final class Recipients
    {
        /**
         * The most recipients a message is sent to: the fewest an SMTP server must take (RFC 5321
         * §4.5.3.1.8).
         */
        public const int MOST_RECIPIENTS = 100;

        /**
         * Those written in the `To` field.
         *
         * @var list<Mailbox>
         */
        public readonly array $to;

        /**
         * Those written in the `Cc` field.
         *
         * @var list<Mailbox>
         */
        public readonly array $cc;

        /**
         * Those the message goes to unnamed in it.
         *
         * @var list<Mailbox>
         */
        public readonly array $bcc;

        /**
         * The recipients in `to`, `cc` and `bcc`, none where it is left out.
         *
         * @param list<Mailbox> $to
         * @param list<Mailbox>|null $cc
         * @param list<Mailbox>|null $bcc
         *
         * @throws MailError of `no_recipient` where they name none, of `too_many_recipients` where they
         *                   name more than `MOST_RECIPIENTS`, and of `repeated_recipient` where they name
         *                   one address twice, in any case of its domain
         * @throws TypeError where one is no `Mailbox`
         */
        public function __construct(array $to, ?array $cc = null, ?array $bcc = null)
        {
        }

        /**
         * The place of the recipient at `index` of the envelope, which a `MailError`'s `$recipient`
         * names, such as `cc[1]`: `to`, then `cc`, then `bcc`. `null` where there is none.
         *
         * @throws ValueError where `index` is below 0
         */
        public function position(int $index): ?string
        {
        }
    }

    /**
     * Whom a message is sent from and to, as SMTP's `MAIL FROM` and `RCPT TO` say it, apart from what
     * its header says.
     */
    final class Envelope
    {
        /** The address it is sent from. */
        public readonly Address $from;

        /**
         * Every address it goes to.
         *
         * @var list<Address>
         */
        public readonly array $to;

        /**
         * A message sent from `from` to each of `to`, in its order.
         *
         * @param list<Address> $to
         *
         * @throws MailError as `Recipients`' constructor says of `to`
         * @throws TypeError where one is no `Address`
         */
        public function __construct(Address $from, array $to)
        {
        }

        /** Whether an address of it is beyond ASCII, which only a server that offers SMTPUTF8 takes. */
        public function needsUtf8(): bool
        {
        }
    }

    /**
     * A file a message carries, written as a part of its own: its media type, its name, and its bytes in
     * base64. An inline part is one the HTML shows by its content id, as `<img src="cid:…">`. Its name,
     * its type and its content id are checked as it is made, so none adds a field or a part. Its bytes
     * may be anything the caller sends, an invoice or a key, so they leave through methods alone and no
     * printing shows them.
     */
    final class Attachment
    {
        /** The most bytes of an attachment's name. */
        public const int MOST_FILENAME = 255;

        /** The most bytes of an attachment's media type. */
        public const int MOST_MEDIA_TYPE = 255;

        /** The most attachments one message carries, its inline parts among them. */
        public const int MOST_ATTACHMENTS = 100;

        /** The most characters of a line of base64 (RFC 2045 §6.8). */
        public const int MOST_BASE64_LINE = 76;

        /** The boundary between a message's text and its attachments. */
        public const string MIXED_BOUNDARY = '=_mixed';

        /** The boundary between a message's HTML and the inline parts it shows. */
        public const string RELATED_BOUNDARY = '=_related';

        /** The name it is saved by. */
        public readonly string $filename;

        /** Its media type, in lower case. */
        public readonly string $mediaType;

        /** Its content id, without its angle brackets, where it is an inline part. */
        public readonly ?string $contentId;

        /**
         * `content`, named `filename`, of the media type `media_type`, such as `application/pdf`, which
         * is written in lower case.
         *
         * @throws MailError of `bad_filename` where `filename` is not the name of a file a reader saves,
         *                   and of `bad_media_type` where `media_type` is not a type and a subtype, or is
         *                   a `multipart` or `message` type
         */
        public function __construct(
            string $filename,
            string $media_type,
            #[SensitiveParameter]
            string $content,
        ) {
        }

        /**
         * The same file as an inline part the HTML shows by `content_id`, such as `logo@example.org`,
         * with its angle brackets or without them.
         *
         * @throws MailError of `bad_content_id` where `content_id` is not a dot-atom of ASCII, `@` and a
         *                   host name, of at most `MessageId::MOST_MESSAGE_ID` bytes
         */
        public function inline(string $content_id): self
        {
        }

        /** Its bytes. */
        public function content(): string
        {
        }

        /**
         * The `cid:` URL the HTML shows it by, such as `cid:logo@example.org`, where it is an inline
         * part.
         */
        public function url(): ?string
        {
        }

        /**
         * The part it is written as: its fields, a blank line, and its bytes in base64 in lines of
         * `MOST_BASE64_LINE` characters, each ended by CRLF.
         */
        public function part(): string
        {
        }
    }

    /**
     * A message to write: who sends it, whom it goes to, what it says and how it threads. Each setting
     * answers a new message. What it says holds a sign-in link or a code as often as anything, so it has
     * no property and no printing shows its subject, its bodies or its fields.
     */
    final class Message
    {
        /** The boundary between a message's alternatives (RFC 2046 §5.1.1). */
        public const string BOUNDARY = '=_alternative';

        /**
         * A message from `from` to `recipients`, known by `id` and dated `date`, with no subject and an
         * empty plain-text body.
         */
        public function __construct(Mailbox $from, Recipients $recipients, MessageId $id, DateTimeInterface $date)
        {
        }

        /** The same message, its replies going to `mailbox` rather than to its sender. */
        public function replyTo(Mailbox $mailbox): self
        {
        }

        /** The same message, its subject `subject` made one line: every run of whitespace one space. */
        public function subject(#[SensitiveParameter] string $subject): self
        {
        }

        /** The same message, its plain-text body `text`. */
        public function text(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The same message, with `html` as the alternative to its plain text, written after it as the
         * one a reader prefers.
         */
        public function html(#[SensitiveParameter] string $html): self
        {
        }

        /**
         * The same message, replying to `parent`, whose own `References` were `earlier`: it is written
         * `In-Reply-To` `parent`, and its `References` are `earlier` then `parent`.
         *
         * @param list<MessageId>|null $earlier
         *
         * @throws TypeError where one of `earlier` is no `MessageId`
         */
        public function inReplyTo(MessageId $parent, ?array $earlier = null): self
        {
        }

        /**
         * The same message, its `bcc` written in a `Bcc` field, for a transport that reads a message's
         * recipients from its fields alone.
         */
        public function bccWritten(): self
        {
        }

        /**
         * The same message, with the field `name` holding `value` made one line, written after its own
         * fields, such as `Auto-Submitted: auto-generated` or a `List-Unsubscribe`.
         *
         * @throws MailError of `bad_field_name` where `name` is not a field's name, and of
         *                   `reserved_field` where it is one the message writes itself, or one added
         *                   already, in any case
         */
        public function field(string $name, #[SensitiveParameter] string $value): self
        {
        }

        /**
         * The same message, carrying `attachment` after its text, or, where it is an inline part, after
         * its HTML.
         *
         * @throws MailError of `too_many_attachments` where it carries `Attachment::MOST_ATTACHMENTS`
         *                   already, and of `repeated_content_id` where `attachment` is an inline part
         *                   of a content id one it carries has, in any case
         */
        public function attach(Attachment $attachment): self
        {
        }

        /**
         * The message as it is sent, at most `most` bytes, and its envelope: CRLF lines none longer than
         * 998 bytes, every part in the encoding every reader reads.
         *
         * @throws MailError of `inline_without_html` where it carries an inline part and has no HTML to
         *                   show it, and of `too_large` where it would be longer than `most` bytes,
         *                   refused before its attachments are written in base64
         * @throws ValueError where `most` is below 0
         */
        public function written(int $most): Written
        {
        }
    }

    /**
     * A message as written, and the envelope it is sent in. The message is what it says, so it leaves
     * through `text()` alone.
     */
    final class Written
    {
        /** Its envelope: its sender's address, and every recipient's, `bcc` among them. */
        public readonly Envelope $envelope;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The message. */
        public function text(): string
        {
        }
    }
}
