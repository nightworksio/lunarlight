<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Bytes\Lists;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A message to write: who sends it, whom it goes to, what it says and how it threads.
 *
 * Each field it writes stands once: its own from its parts, and those a caller adds with
 * {@see self::field()}. Every address and name is a {@see Mailbox}, read and checked, and every
 * text of a field is written so that it ends no line: no text it is handed adds a field, a
 * recipient or a part. Each method answers a new message and leaves this one as it was.
 *
 * What it says, its subject, its bodies and the fields a caller adds, is held in a
 * `SensitiveParameterValue`, so neither `var_export`, a cast to an array nor `json_encode` reads
 * it, and a message is not serialised: a message holds a sign-in link or a code as often as
 * anything.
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

    /** Its subject, its bodies and the fields a caller adds, out of every dump's reach. */
    private SensitiveParameterValue $held;

    /**
     * @param list<MessageId> $references
     * @param list<array{string, string}> $fields
     * @param list<Attachment> $attachments
     */
    private function __construct(
        private Mailbox $from,
        private ?Mailbox $replyTo,
        private Recipients $recipients,
        #[SensitiveParameter]
        string $subject,
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        ?string $html,
        private MessageId $id,
        private ?MessageId $inReplyTo,
        #[SensitiveParameter]
        private array $references,
        private DateTimeImmutable $date,
        private bool $blind,
        #[SensitiveParameter]
        array $fields,
        #[SensitiveParameter]
        private array $attachments,
    ) {
        $this->held = new SensitiveParameterValue([
            'subject' => $subject,
            'text' => $text,
            'html' => $html,
            'fields' => $fields,
        ]);
    }

    /**
     * A message from `from` to `recipients`, known by `id` and dated `date`, with no subject and an
     * empty plain-text body.
     */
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

    /**
     * The same message, its subject `subject` made one line ({@see Mail::oneLine()}): a subject is
     * one line of a list of messages.
     */
    public function subject(#[SensitiveParameter] string $subject): self
    {
        return $this->with(subject: Mail::oneLine($subject));
    }

    /** The same message, its plain-text body `text`. */
    public function text(#[SensitiveParameter] string $text): self
    {
        return $this->with(text: Characters::text($text));
    }

    /**
     * The same message, with `html` as the alternative to its plain text (RFC 2046 §5.1.4), written
     * after it as the one a reader prefers.
     */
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
    public function inReplyTo(MessageId $parent, #[SensitiveParameter] array $earlier = []): self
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
        $fields = $this->held()['fields'];
        $taken = [...self::RESERVED, ...array_column($fields, 0)];
        foreach ($taken as $reserved) {
            if (strcasecmp($reserved, $name) === 0) {
                throw new MailError(Kind::ReservedField);
            }
        }
        if (strncasecmp($name, 'Content-', 8) === 0) {
            throw new MailError(Kind::ReservedField);
        }

        return $this->with(fields: [...$fields, [$name, Mail::oneLine($value)]]);
    }

    /**
     * The same message, carrying `attachment` after its text and the attachments it carries
     * already (RFC 2046 §5.1.3), or, where it is an inline part ({@see Attachment::inline()}),
     * after its HTML and the inline parts it carries already (RFC 2387).
     *
     * @throws MailError {@see Kind::TooManyAttachments} where it carries {@see Attachment::MOST}
     *                   already, inline parts among them, and {@see Kind::RepeatedContentId} where
     *                   `attachment` is an inline part of a content id one it carries has, in any
     *                   case, as no reader could tell which of the two the HTML shows
     */
    public function attach(Attachment $attachment): self
    {
        if (\count($this->attachments) >= Attachment::MOST) {
            throw new MailError(Kind::TooManyAttachments);
        }
        if ($attachment->contentId !== null) {
            foreach ($this->attachments as $carried) {
                // RFC 5322 holds an id's left part to its case, but a reader that finds a `cid:`
                // URL's part may not, and an id is ASCII, so no two ids a reader could mix up
                // stand in one message.
                if ($carried->contentId !== null && strcasecmp($carried->contentId, $attachment->contentId) === 0) {
                    throw new MailError(Kind::RepeatedContentId);
                }
            }
        }

        return $this->with(attachments: [...$this->attachments, $attachment]);
    }

    /**
     * The message as it is sent, at most `most` bytes, and its envelope: CRLF lines of printable
     * ASCII, a space or a tab, none longer than 998 bytes; an address beyond ASCII is written in
     * UTF-8 (RFC 6532), which only a server that offers SMTPUTF8 takes.
     *
     * Its body is the one each part is read in by every reader, as the mail clients that write
     * HTML with images write it:
     *
     *     multipart/mixed                  where it carries attachments
     *       multipart/alternative          where it has HTML
     *         text/plain
     *         multipart/related            where it carries inline parts
     *           text/html                  the root, which shows them
     *           each inline part
     *       each attachment
     *
     * The inline parts stand beside the HTML alone: a reader that shows the plain text lists none
     * of them, and one that shows the HTML finds each by its content id in the part the HTML
     * stands in (RFC 2387 §3: the root is the first part, of the type the `type` parameter names).
     *
     * @throws MailError {@see Kind::InlineWithoutHtml} where it carries an inline part and has no
     *                   HTML to show it, and {@see Kind::TooLarge} where the message would be
     *                   longer than `most` bytes
     */
    public function written(int $most): Written
    {
        $held = $this->held();
        $inline = $attached = [];
        foreach ($this->attachments as $part) {
            if ($part->contentId === null) {
                $attached[] = $part;
            } else {
                $inline[] = $part;
            }
        }
        if ($held['html'] === null && $inline !== []) {
            throw new MailError(Kind::InlineWithoutHtml);
        }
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
        if ($held['subject'] !== '') {
            $head->start('Subject');
            $head->unstructured($held['subject']);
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
        foreach ($held['fields'] as [$name, $value]) {
            $head->start($name);
            $head->unstructured($value);
            $head->end();
        }
        $head->start('MIME-Version');
        $head->token('1.0');
        $head->end();
        $message = $head->text();
        $body = $this->body($inline);
        if ($attached !== []) {
            $body = self::multipart(
                'multipart/mixed',
                Attachment::MIXED_BOUNDARY,
                [$body, ...array_map(static fn(Attachment $part): array => [$part], $attached)],
            );
        }
        // The length is worked out first, so a message over its bound is refused before its
        // attachments are written in base64.
        $length = \strlen($message);
        foreach ($body as $piece) {
            $length += \is_string($piece) ? \strlen($piece) : $piece->length();
        }
        if ($length > $most) {
            throw MailError::tooLarge($length, $most);
        }
        foreach ($body as $piece) {
            $message .= \is_string($piece) ? $piece : $piece->part();
        }

        return new Written(
            $message,
            Envelope::of($this->from->address, $this->recipients->envelope()),
        );
    }

    /**
     * Whom it is from and to, how it threads and what it attaches, and how long its subject and its
     * bodies are and how many fields it adds, never what they say: a message holds a sign-in link
     * or a code as often as anything.
     *
     * @return array{
     *     from: Mailbox, replyTo: ?Mailbox, recipients: Recipients, subjectBytes: int, textBytes: int,
     *     htmlBytes: ?int, id: MessageId, inReplyTo: ?MessageId, references: list<MessageId>,
     *     date: DateTimeImmutable, blind: bool, fields: int, attachments: list<Attachment>,
     * }
     */
    public function __debugInfo(): array
    {
        $held = $this->held();

        return [
            'from' => $this->from,
            'replyTo' => $this->replyTo,
            'recipients' => $this->recipients,
            'subjectBytes' => \strlen($held['subject']),
            'textBytes' => \strlen($held['text']),
            'htmlBytes' => $held['html'] === null ? null : \strlen($held['html']),
            'id' => $this->id,
            'inReplyTo' => $this->inReplyTo,
            'references' => $this->references,
            'date' => $this->date,
            'blind' => $this->blind,
            'fields' => \count($held['fields']),
            'attachments' => $this->attachments,
        ];
    }

    /**
     * The message's text as a part: its plain text alone, or the plain text and the HTML as
     * alternatives, the HTML beside the `inline` parts it shows where there are any. Each piece is
     * text as it is written, or an attachment, whose length is known before its base64 is written.
     *
     * @param list<Attachment> $inline
     *
     * @return list<string|Attachment>
     */
    private function body(#[SensitiveParameter] array $inline): array
    {
        $held = $this->held();
        $plain = self::part('text/plain', $held['text']);
        if ($held['html'] === null) {
            return [$plain];
        }
        $shown = [self::part('text/html', $held['html'])];
        if ($inline !== []) {
            $shown = self::multipart(
                'multipart/related; type="text/html"',
                Attachment::RELATED_BOUNDARY,
                [$shown, ...Lists::map(static fn(Attachment $part): array => [$part], $inline)],
            );
        }

        return self::multipart('multipart/alternative', self::BOUNDARY, [[$plain], $shown]);
    }

    /**
     * `parts` as one multipart entity of `media` (RFC 2046 §5.1.1): its `Content-Type` naming
     * `boundary`, a blank line, each part after its delimiter and followed by the CRLF the next
     * delimiter starts with, and the close delimiter.
     *
     * @param list<list<string|Attachment>> $parts
     *
     * @return list<string|Attachment>
     */
    private static function multipart(
        #[SensitiveParameter]
        string $media,
        #[SensitiveParameter]
        string $boundary,
        #[SensitiveParameter]
        array $parts,
    ): array {
        $pieces = ["Content-Type: {$media}; boundary=\"{$boundary}\"\r\n\r\n"];
        foreach ($parts as $part) {
            $pieces = [...$pieces, "--{$boundary}\r\n", ...$part, "\r\n"];
        }
        $pieces[] = "--{$boundary}--\r\n";

        return $pieces;
    }

    /** A body part's fields and its body in the quoted-printable encoding. */
    private static function part(#[SensitiveParameter] string $media, #[SensitiveParameter] string $body): string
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
        #[SensitiveParameter]
        ?string $subject = null,
        #[SensitiveParameter]
        ?string $text = null,
        #[SensitiveParameter]
        ?string $html = null,
        ?MessageId $inReplyTo = null,
        #[SensitiveParameter]
        ?array $references = null,
        ?bool $blind = null,
        #[SensitiveParameter]
        ?array $fields = null,
        #[SensitiveParameter]
        ?array $attachments = null,
    ): self {
        $held = $this->held();

        return new self(
            $this->from,
            $replyTo ?? $this->replyTo,
            $this->recipients,
            $subject ?? $held['subject'],
            $text ?? $held['text'],
            $html ?? $held['html'],
            $this->id,
            $inReplyTo ?? $this->inReplyTo,
            $references ?? $this->references,
            $this->date,
            $blind ?? $this->blind,
            $fields ?? $held['fields'],
            $attachments ?? $this->attachments,
        );
    }

    /**
     * What {@see Message::$held} keeps.
     *
     * @return array{subject: string, text: string, html: ?string, fields: list<array{string, string}>}
     */
    private function held(): array
    {
        /** @var array{subject: string, text: string, html: ?string, fields: list<array{string, string}>} */
        return $this->held->getValue();
    }
}
