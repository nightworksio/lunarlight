<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;
use SensitiveParameter;

/**
 * A message to write: who sends it, whom it goes to, what it says and how it threads.
 *
 * Each field it writes stands once: its own from its parts, and those a caller adds with
 * {@see self::field()}. Every address and name is a {@see Mailbox}, read and checked, and every
 * text of a field is written so that it ends no line: no text it is handed adds a field, a
 * recipient or a part. Each method answers a new message and leaves this one as it was.
 */
final readonly class Message
{
    /**
     * The boundary between a message's alternatives (RFC 2046 §5.1.1). It holds `=_`, which no
     * quoted-printable body holds (RFC 2045 §6.7), so no body holds the boundary, whatever it says.
     */
    public const string BOUNDARY = '=_alternative';

    /**
     * The fields a message writes itself from its own parts, which {@see self::field()} refuses
     * so that each stands once. A field whose name starts with `Content-` is refused too: a
     * part's fields are the writer's.
     */
    private const array RESERVED = [
        'Bcc', 'Cc', 'Date', 'From', 'In-Reply-To', 'MIME-Version', 'Message-ID', 'References', 'Reply-To',
        'Sender', 'Subject', 'To',
    ];

    /**
     * @param list<MessageId> $references
     * @param list<array{string, string}> $fields
     * @param list<Attachment> $attachments
     */
    private function __construct(
        private Mailbox $from,
        private ?Mailbox $replyTo,
        private Recipients $recipients,
        private string $subject,
        private string $text,
        private ?string $html,
        private MessageId $id,
        private ?MessageId $inReplyTo,
        private array $references,
        private DateTimeImmutable $date,
        private bool $blind,
        private array $fields,
        private array $attachments,
    ) {}

    /** A message from `from` to `recipients`, known by `id` and dated `date`, with no subject and an empty plain-text body. */
    public static function of(Mailbox $from, Recipients $recipients, MessageId $id, DateTimeInterface $date): self
    {
        return new self(
            $from,
            null,
            $recipients,
            '',
            '',
            null,
            $id,
            null,
            [],
            DateTimeImmutable::createFromInterface($date),
            false,
            [],
            [],
        );
    }

    /** The same message, its replies going to `mailbox` rather than to its sender. */
    public function replyTo(Mailbox $mailbox): self
    {
        return $this->with(replyTo: $mailbox);
    }

    /** The same message, its subject `subject` made one line ({@see Mail::oneLine()}): a subject is one line of a list of messages. */
    public function subject(#[SensitiveParameter] string $subject): self
    {
        return $this->with(subject: Mail::oneLine($subject));
    }

    /** The same message, its plain-text body `text`. */
    public function text(#[SensitiveParameter] string $text): self
    {
        return $this->with(text: Characters::text($text));
    }

    /** The same message, with `html` as the alternative to its plain text (RFC 2046 §5.1.4), written after it as the one a reader prefers. */
    public function html(#[SensitiveParameter] string $html): self
    {
        return $this->with(html: Characters::text($html));
    }

    /**
     * The same message, replying to `parent`, whose own `References` were `earlier`
     * (RFC 5322 §3.6.4): it is written `In-Reply-To` `parent`, and its `References` are
     * `earlier` then `parent`.
     *
     * @param list<MessageId> $earlier
     */
    public function inReplyTo(MessageId $parent, array $earlier = []): self
    {
        return $this->with(inReplyTo: $parent, references: $earlier);
    }

    /**
     * The same message, its `bcc` written in a `Bcc` field, for a transport that reads a
     * message's recipients from its fields alone. Otherwise a blind copy stands in the envelope
     * alone.
     */
    public function bccWritten(): self
    {
        return $this->with(blind: true);
    }

    /**
     * The same message, with the field `name` holding `value` made one line, written after its
     * own fields as unstructured text, such as `Auto-Submitted: auto-generated` (RFC 3834 §5) or
     * a `List-Unsubscribe`.
     *
     * @throws MailError {@see Kind::BadFieldName} where `name` is not a field's name, and
     *                   {@see Kind::ReservedField} where it is one the message writes itself, or one added
     *                   already, in any case
     */
    public function field(string $name, #[SensitiveParameter] string $value): self
    {
        if (!Head::named($name)) {
            throw new MailError(Kind::BadFieldName);
        }
        $taken = [...self::RESERVED, ...array_column($this->fields, 0)];
        foreach ($taken as $reserved) {
            if (strcasecmp($reserved, $name) === 0) {
                throw new MailError(Kind::ReservedField);
            }
        }
        if (strncasecmp($name, 'Content-', 8) === 0) {
            throw new MailError(Kind::ReservedField);
        }

        return $this->with(fields: [...$this->fields, [$name, Mail::oneLine($value)]]);
    }

    /**
     * The same message, carrying `attachment` after its text and the attachments it carries
     * already (RFC 2046 §5.1.3).
     *
     * @throws MailError {@see Kind::TooManyAttachments} where it carries {@see Attachment::MOST} already
     */
    public function attach(Attachment $attachment): self
    {
        if (\count($this->attachments) >= Attachment::MOST) {
            throw new MailError(Kind::TooManyAttachments);
        }

        return $this->with(attachments: [...$this->attachments, $attachment]);
    }

    /**
     * The message as it is sent, at most `most` bytes, and its envelope: CRLF lines of printable
     * ASCII, a space or a tab, none longer than 998 bytes; an address beyond ASCII is written in
     * UTF-8 (RFC 6532), which only a server that offers SMTPUTF8 takes.
     *
     * @throws MailError {@see Kind::TooLarge} where the message would be longer than `most` bytes
     */
    public function written(int $most): Written
    {
        $head = new Head();
        $head->start('Date');
        $head->token(Mail::date($this->date));
        $head->end();
        $head->start('From');
        $head->mailbox($this->from, true);
        $head->end();
        if ($this->replyTo !== null) {
            $head->start('Reply-To');
            $head->mailbox($this->replyTo, true);
            $head->end();
        }
        $head->listed('To', ...$this->recipients->to);
        $head->listed('Cc', ...$this->recipients->cc);
        if ($this->blind) {
            $head->listed('Bcc', ...$this->recipients->bcc);
        }
        if ($this->subject !== '') {
            $head->start('Subject');
            $head->unstructured($this->subject);
            $head->end();
        }
        $head->start('Message-ID');
        $head->token((string) $this->id);
        $head->end();
        if ($this->inReplyTo !== null) {
            $head->start('In-Reply-To');
            $head->token((string) $this->inReplyTo);
            $head->end();
            $head->start('References');
            foreach ([...$this->references, $this->inReplyTo] as $earlier) {
                $head->token((string) $earlier);
            }
            $head->end();
        }
        foreach ($this->fields as [$name, $value]) {
            $head->start($name);
            $head->unstructured($value);
            $head->end();
        }
        $head->start('MIME-Version');
        $head->token('1.0');
        $head->end();
        $message = $head->text();
        $body = $this->body();
        if ($this->attachments === []) {
            $message .= $body;
            if (\strlen($message) > $most) {
                throw MailError::tooLarge(\strlen($message), $most);
            }
        } else {
            $message .= 'Content-Type: multipart/mixed; boundary="' . Attachment::MIXED_BOUNDARY . "\"\r\n\r\n";
            $delimiter = '--' . Attachment::MIXED_BOUNDARY . "\r\n";
            $close = '--' . Attachment::MIXED_BOUNDARY . "--\r\n";
            // Each part is followed by the CRLF its delimiter starts with, and the length is
            // worked out first, so a message over its bound is refused before its attachments are
            // written in base64.
            $length = \strlen($message) + \strlen($close) + \strlen($delimiter) + \strlen($body) + 2;
            foreach ($this->attachments as $attachment) {
                $length += \strlen($delimiter) + $attachment->length() + 2;
            }
            if ($length > $most) {
                throw MailError::tooLarge($length, $most);
            }
            $message .= $delimiter . $body;
            foreach ($this->attachments as $attachment) {
                $message .= "\r\n{$delimiter}{$attachment->part()}";
            }
            $message .= "\r\n{$close}";
        }

        return new Written(
            $message,
            Envelope::of($this->from->address, $this->recipients->envelope()),
        );
    }

    /** The message's text as a part: its plain text alone, or the plain text and the HTML as alternatives. */
    private function body(): string
    {
        if ($this->html === null) {
            return self::part('text/plain', $this->text);
        }
        $body = 'Content-Type: multipart/alternative; boundary="' . self::BOUNDARY . "\"\r\n\r\n";
        foreach ([['text/plain', $this->text], ['text/html', $this->html]] as [$media, $text]) {
            $body .= '--' . self::BOUNDARY . "\r\n" . self::part($media, $text) . "\r\n";
        }

        return $body . '--' . self::BOUNDARY . "--\r\n";
    }

    /** A body part's fields and its body in the quoted-printable encoding. */
    private static function part(string $media, string $body): string
    {
        return "Content-Type: {$media}; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n"
            . Mail::quotedPrintable($body);
    }

    /**
     * @param ?list<MessageId> $references
     * @param ?list<array{string, string}> $fields
     * @param ?list<Attachment> $attachments
     */
    private function with(
        ?Mailbox $replyTo = null,
        ?string $subject = null,
        ?string $text = null,
        ?string $html = null,
        ?MessageId $inReplyTo = null,
        ?array $references = null,
        ?bool $blind = null,
        ?array $fields = null,
        ?array $attachments = null,
    ): self {
        return new self(
            $this->from,
            $replyTo ?? $this->replyTo,
            $this->recipients,
            $subject ?? $this->subject,
            $text ?? $this->text,
            $html ?? $this->html,
            $this->id,
            $inReplyTo ?? $this->inReplyTo,
            $references ?? $this->references,
            $this->date,
            $blind ?? $this->blind,
            $fields ?? $this->fields,
            $attachments ?? $this->attachments,
        );
    }
}
