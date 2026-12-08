<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use SensitiveParameter;

/** Whom a message goes to: `to` and `cc` written in its header, `bcc` in its envelope alone. */
final readonly class Recipients
{
    /** The most recipients a message is sent to: the fewest an SMTP server must take (RFC 5321 §4.5.3.1.8). */
    public const int MOST = 100;

    /**
     * @param list<Mailbox> $to those written in the `To` field
     * @param list<Mailbox> $cc those written in the `Cc` field
     * @param list<Mailbox> $bcc those the message goes to unnamed in it
     */
    private function __construct(
        #[SensitiveParameter]
        public array $to,
        #[SensitiveParameter]
        public array $cc,
        #[SensitiveParameter]
        public array $bcc,
    ) {}

    /**
     * The recipients in `to`, `cc` and `bcc`.
     *
     * @param list<Mailbox> $to
     * @param list<Mailbox> $cc
     * @param list<Mailbox> $bcc
     *
     * @throws MailError {@see Kind::NoRecipient} where they name none, {@see Kind::TooManyRecipients}
     *                   where they name more than {@see self::MOST}, and {@see Kind::RepeatedRecipient} where they
     *                   name one address twice, in any case of its domain
     */
    public static function of(
        #[SensitiveParameter]
        array $to,
        #[SensitiveParameter]
        array $cc = [],
        #[SensitiveParameter]
        array $bcc = [],
    ): self {
        $recipients = new self($to, $cc, $bcc);
        self::counted($recipients->envelope());

        return $recipients;
    }

    /**
     * Each recipient, `to`, then `cc`, then `bcc`, with its place.
     *
     * @return list<array{Position, Mailbox}>
     */
    public function positioned(): array
    {
        $positioned = [];
        foreach ([[Listed::To, $this->to], [Listed::Cc, $this->cc], [Listed::Bcc, $this->bcc]] as [$list, $mailboxes]) {
            foreach ($mailboxes as $at => $mailbox) {
                $positioned[] = [new Position($list, $at), $mailbox];
            }
        }

        return $positioned;
    }

    /** The place of the recipient at `index` of the envelope, which a {@see MailError::$recipient} names. */
    public function position(int $index): ?Position
    {
        return ($this->positioned()[$index] ?? null)[0] ?? null;
    }

    /**
     * Every address the message goes to: `to`, then `cc`, then `bcc`.
     *
     * @return list<Address>
     */
    public function envelope(): array
    {
        return array_map(
            static fn(Mailbox $mailbox): Address => $mailbox->address,
            [...$this->to, ...$this->cc, ...$this->bcc],
        );
    }

    /**
     * Whether `addresses` are recipients one message goes to: at least one, at most
     * {@see self::MOST}, each once.
     *
     * @internal
     *
     * @param list<Address> $addresses
     *
     * @throws MailError
     */
    public static function counted(#[SensitiveParameter] array $addresses): void
    {
        if ($addresses === []) {
            throw new MailError(Kind::NoRecipient);
        }
        if (\count($addresses) > self::MOST) {
            throw new MailError(Kind::TooManyRecipients);
        }
        foreach ($addresses as $at => $address) {
            foreach (\array_slice($addresses, $at + 1) as $other) {
                if ($address->same($other)) {
                    throw new MailError(Kind::RepeatedRecipient);
                }
            }
        }
    }
}
