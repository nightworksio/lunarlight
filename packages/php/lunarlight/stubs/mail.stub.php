<?php

// The classes ext-lunarlight registers for `mail`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Mail\`: why an address, a message or a dialogue was refused, an address,
// a mailbox and a message's id, and each part of a message written alone. A message and what it
// carries are in `mail-message.stub.php`, an SMTP dialogue in `mail-dialogue.stub.php`, and a
// provider's HTTP API in `mail-vendors.stub.php`. A plain value is a `readonly` property, which the
// extension serves by a getter, and what a message says is a method. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Mail {
    use DateTimeInterface;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;

    /** What went wrong with an address, a message or a dialogue, by the name each has in every language. */
    enum Reason: string
    {
        /** The text holds nothing. */
        case Empty = 'empty';

        /** The text holds a control character, a line break among them. */
        case Control = 'control';

        /** The text has no `@`, or text around its angle brackets. */
        case Unaddressed = 'unaddressed';

        /** The local part is not a dot-atom of at most `Address::MOST_LOCAL` bytes. */
        case BadLocal = 'bad_local';

        /** The domain is not ASCII labels of letters, digits and hyphens. */
        case BadDomain = 'bad_domain';

        /** The address is longer than `Address::MOST_ADDRESS` bytes. */
        case TooLong = 'too_long';

        /**
         * The display name holds a character that is not written in one, or is longer than
         * `Mailbox::MOST_NAME` bytes.
         */
        case BadName = 'bad_name';

        /** A message id is not a dot-atom, `@` and a domain. */
        case BadMessageId = 'bad_message_id';

        /** A message names no recipient. */
        case NoRecipient = 'no_recipient';

        /** A message names more than `Recipients::MOST_RECIPIENTS` recipients. */
        case TooManyRecipients = 'too_many_recipients';

        /** A message names one address twice. */
        case RepeatedRecipient = 'repeated_recipient';

        /**
         * A header field's name is not printable ASCII without a colon, or is longer than a field's
         * name is written.
         */
        case BadFieldName = 'bad_field_name';

        /**
         * A header field is one the message writes itself, from its own parts, so that it stands
         * once.
         */
        case ReservedField = 'reserved_field';

        /** An attachment's name is not one a file is saved by. */
        case BadFilename = 'bad_filename';

        /** An attachment's media type is not a type and a subtype, or is a composite one. */
        case BadMediaType = 'bad_media_type';

        /** A message carries more than `Attachment::MOST_ATTACHMENTS` attachments. */
        case TooManyAttachments = 'too_many_attachments';

        /** An inline part's content id is not a dot-atom, `@` and a domain. */
        case BadContentId = 'bad_content_id';

        /** A message carries two inline parts of one content id. */
        case RepeatedContentId = 'repeated_content_id';

        /** A message carries an inline part and no HTML to show it. */
        case InlineWithoutHtml = 'inline_without_html';

        /**
         * A message is longer than its bound, or than the server takes, as `$bytes` and `$most`
         * say.
         */
        case TooLarge = 'too_large';

        /** A message holds a carriage return or a line feed outside a CRLF pair. */
        case BareLineEnd = 'bare_line_end';

        /** A message holds a line longer than 998 bytes. */
        case LineTooLong = 'line_too_long';

        /** The server answered with something that is no SMTP reply. */
        case UnreadableReply = 'unreadable_reply';

        /** The server answered with a reply longer than is read. */
        case ReplyTooLong = 'reply_too_long';

        /** The name the client greets with is neither a host name nor an address literal. */
        case BadHello = 'bad_hello';

        /** A user name or a password cannot be carried by its mechanism. */
        case BadCredentials = 'bad_credentials';

        /** The server refused what was asked, with a reply that is not transient. */
        case Refused = 'refused';

        /** The server answered with a transient failure: the same may pass later. */
        case Transient = 'transient';

        /** The server does not offer STARTTLS, which the dialogue requires. */
        case NoStartTls = 'no_starttls';

        /** The server sent more after its answer to STARTTLS, before TLS began. */
        case Injected = 'injected';

        /** The server sent a reply nothing asked for. */
        case OutOfTurn = 'out_of_turn';

        /** The server does not offer the mechanism the dialogue signs in by. */
        case NoMechanism = 'no_mechanism';

        /** The dialogue would send a credential over a connection that is not secured. */
        case Cleartext = 'cleartext';

        /** The server does not offer SMTPUTF8, which an address beyond ASCII needs. */
        case NoSmtpUtf8 = 'no_smtputf8';

        /** The dialogue was handed what it did not ask for. */
        case Unasked = 'unasked';

        /**
         * The connection to the server failed or fell silent: only Rust's driver over a connection
         * fails so.
         */
        case Unanswered = 'unanswered';
    }

    /** Where in a dialogue a server answered, by the name each has in every language. */
    enum Stage: string
    {
        /** The server's greeting, before anything was said. */
        case Greeting = 'greeting';

        /** `EHLO`. */
        case Hello = 'hello';

        /** `STARTTLS`. */
        case StartTls = 'starttls';

        /** `AUTH`, and each step of it. */
        case Auth = 'auth';

        /** `MAIL FROM`. */
        case Mail = 'mail';

        /** `RCPT TO`. */
        case Recipient = 'recipient';

        /** `DATA`. */
        case Data = 'data';

        /** The message, after `DATA`. */
        case Message = 'message';
    }

    /**
     * Why an address, a message or a dialogue was refused: its reason, with the stage, the server's
     * codes, the recipient's place and the sizes that did not fit where they are part of it; never the
     * server's words, which may repeat what the client said.
     */
    final class MailError extends RuntimeException implements Explain, Refusal
    {
        /** What went wrong. */
        public readonly Reason $reason;

        /** Where in the dialogue it went wrong, where it was in one. */
        public readonly ?Stage $stage;

        /**
         * The server's three-digit code, where its reply is the reason. It is `Exception`'s own
         * property, which PHP lets no class declare again with a type or as `readonly`, so its type
         * and that it is only read are said here.
         *
         * @var ?int
         *
         * @readonly
         */
        public $code;

        /** The server's enhanced status code (RFC 3463), such as `5.7.8`, where its reply gave one. */
        public readonly ?string $enhanced;

        /** The place of the recipient the server refused, in the envelope's order from 0, never its address. */
        public readonly ?int $recipient;

        /** How many bytes the message is, where its size is the reason. */
        public readonly ?int $bytes;

        /** How many bytes the message may be, where its size is the reason. */
        public readonly ?int $most;

        /** Whether the same may pass if it is tried again later: the server answered with a transient failure. */
        public readonly bool $transient;

        private function __construct()
        {
        }

        /** What went wrong. */
        public function reason(): Reason
        {
        }

        /** What went wrong, in `snake_case`, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * An address, `local@domain`, as a header and an envelope write it: a dot-atom local part and an
     * ASCII domain of host-name labels. It holds no space, control character, comma, quote or angle
     * bracket, so no text read as one adds a field or a recipient. Only its static methods make one.
     */
    final class Address
    {
        /** The most bytes of a local part (RFC 5321 §4.5.3.1.1). */
        public const int MOST_LOCAL = 64;

        /** The most bytes of a domain's label (RFC 1035 §2.3.4). */
        public const int MOST_LABEL = 63;

        /** The most bytes of a domain DNS can look up, written with its dots. */
        public const int MOST_DOMAIN = 253;

        /** The most bytes of an address (RFC 5321 §4.5.3.1.3). */
        public const int MOST_ADDRESS = 254;

        /** The part before the `@`. */
        public readonly string $local;

        /** The part after the `@`. */
        public readonly string $domain;

        /** Whether it is ASCII alone, as every address is without SMTPUTF8. */
        public readonly bool $ascii;

        /**
         * The address `text` writes, in ASCII alone.
         *
         * @throws MailError of `empty`, `too_long`, `unaddressed`, `bad_local` or `bad_domain`, which
         *                   repeats nothing of the text
         */
        public static function parse(string $text): self
        {
        }

        /**
         * The address `text` writes, as one is written with SMTPUTF8 (RFC 6531): its local part may
         * hold characters beyond ASCII, and its domain is ASCII still.
         *
         * @throws MailError as `parse()`
         */
        public static function parseUtf8(string $text): self
        {
        }

        /**
         * Whether `text` is a host name, as an address's domain, an SMTP server's host or the domain
         * mail is sent as is one: labels of ASCII letters, digits and hyphens, the last no number.
         */
        public static function isHostName(string $text): bool
        {
        }

        /**
         * Whether `other` names the same mailbox: the local part as written, the domain in any case
         * (RFC 5321 §2.4).
         */
        public function same(self $other): bool
        {
        }

        /** `local@domain`. */
        public function __toString(): string
        {
        }
    }

    /** A mailbox: an address and the display name it is shown by, if any. */
    final class Mailbox
    {
        /** The most bytes of a display name. */
        public const int MOST_NAME = 256;

        /** The display name, where it has one. */
        public readonly ?string $name;

        /** The address. */
        public readonly Address $address;

        /**
         * `address` shown as `name`; a name of whitespace alone, or none, shows none.
         *
         * @throws MailError of `bad_name` where `name` is longer than `MOST_NAME` bytes or holds a
         *                   character that would end a line, close a quoted string or stand for an
         *                   address
         */
        public function __construct(?string $name, Address $address)
        {
        }

        /**
         * The mailbox `text` writes, `local@domain` or `Name <local@domain>`, the name in double quotes
         * or not, its address in ASCII alone. It reads one mailbox and no list, group or comment.
         *
         * @throws MailError of `control`, `empty`, `unaddressed` or `bad_name`, or why its address is
         *                   none, as `Address::parse()` says
         */
        public static function parse(string $text): self
        {
        }

        /**
         * The mailbox `text` writes, its address read as `Address::parseUtf8()` reads one.
         *
         * @throws MailError as `parse()`
         */
        public static function parseUtf8(string $text): self
        {
        }

        /**
         * The mailbox as a person writes it, which `parse()` reads back: `Name <local@domain>`, or its
         * address alone. A header writes it otherwise, quoted or encoded as its name needs.
         */
        public function written(): string
        {
        }
    }

    /**
     * A message's id (RFC 5322 §3.6.4): a dot-atom of ASCII, `@` and a host name, written between angle
     * brackets.
     */
    final class MessageId
    {
        /** The most bytes of a message id between its angle brackets. */
        public const int MOST_MESSAGE_ID = 960;

        /** The id as written inside its angle brackets. */
        public readonly string $id;

        /**
         * The id `left@domain`. Which `left` is unique is the caller's: a random value, or a key of
         * what the message is about, at a domain the sender owns.
         *
         * @throws MailError of `bad_message_id` where it is no such id, or is longer than
         *                   `MOST_MESSAGE_ID` bytes
         */
        public function __construct(string $left, string $domain)
        {
        }

        /**
         * The id `text` writes, with its angle brackets or without them.
         *
         * @throws MailError as the constructor's
         */
        public static function parse(string $text): self
        {
        }

        /** The id between its angle brackets, as a field writes it. */
        public function __toString(): string
        {
        }
    }

    /**
     * Each part of a message written alone: a field, a body in the quoted-printable encoding, a date, a
     * text made one line, and a message as `DATA` carries it. Only its static methods are called.
     */
    final class Mail
    {
        /** The most characters of a line of a header, its CRLF aside (RFC 5322 §2.1.1). */
        public const int MOST_HEADER_LINE = 78;

        /** The most characters of a line that holds an encoded-word. */
        public const int MOST_ENCODED_LINE = 76;

        /** The most characters of one encoded-word (RFC 2047 §2). */
        public const int MOST_ENCODED_WORD = 75;

        /** The most bytes of a field's name. */
        public const int MOST_FIELD_NAME = 77;

        /** The most characters of a line in the quoted-printable encoding (RFC 2045 §6.7). */
        public const int MOST_QUOTED_LINE = 76;

        /** The most bytes of a line of a message, its CRLF aside. */
        public const int MOST_LINE = 998;

        /**
         * The field `name` holding `text` as unstructured text: encoded as RFC 2047 writes a word
         * beyond ASCII, folded within `MOST_HEADER_LINE` characters, and ended by its CRLF.
         *
         * @throws MailError of `bad_field_name` where `name` is no field's name
         */
        public static function unstructuredField(
            string $name,
            #[SensitiveParameter]
            string $text,
        ): string {
        }

        /**
         * The field `name` holding `mailboxes`, each name quoted or encoded as it needs, folded and
         * ended by its CRLF.
         *
         * @param list<Mailbox> $mailboxes
         *
         * @throws MailError of `bad_field_name` where `name` is no field's name, and of `no_recipient`
         *                   where `mailboxes` is empty, as a field lists at least one
         * @throws TypeError where one of them is no `Mailbox`
         */
        public static function addressField(string $name, array $mailboxes): string
        {
        }

        /**
         * `text` in the quoted-printable encoding (RFC 2045 §6.7): each of its lines, ended by CR LF, LF
         * or CR, a line ended by CRLF, and a line longer than `MOST_QUOTED_LINE` characters broken by
         * soft line breaks.
         */
        public static function quotedPrintable(#[SensitiveParameter] string $text): string
        {
        }

        /** `at` as RFC 5322 §3.3 writes a date, in UTC as `+0000`, such as `Fri, 21 Nov 1997 15:55:06 +0000`. */
        public static function date(DateTimeInterface $at): string
        {
        }

        /**
         * `text` as one line: every run of whitespace one space, every other control character removed,
         * no space at either end.
         */
        public static function oneLine(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * `message` as `DATA` carries it: each line that starts with a dot given one more, its last line
         * ended, and the line of a dot that ends it.
         *
         * @throws MailError of `bare_line_end` where it holds a CR or an LF outside a CRLF pair, and of
         *                   `line_too_long` where a line is longer than `MOST_LINE` bytes
         */
        public static function stuffed(#[SensitiveParameter] string $message): string
        {
        }
    }
}
