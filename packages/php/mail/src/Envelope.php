<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use SensitiveParameter;

/** Whom a message is sent from and to, as SMTP's `MAIL FROM` and `RCPT TO` say it, apart from what its header says. */
final readonly class Envelope
{
    /** @param list<Address> $to */
    private function __construct(
        /** The address it is sent from. */
        public Address $from,
        /** @var list<Address> every address it goes to */
        #[SensitiveParameter]
        public array $to,
    ) {}

    /**
     * A message sent from `from` to each of `to`, in its order.
     *
     * @param list<Address> $to
     *
     * @throws MailError as {@see Recipients::of()} says of `to`
     */
    public static function of(Address $from, #[SensitiveParameter] array $to): self
    {
        Recipients::counted($to);

        return new self($from, $to);
    }

    /** Whether an address of it is beyond ASCII, which only a server that offers SMTPUTF8 takes. */
    public function needsUtf8(): bool
    {
        if (!$this->from->isAscii()) {
            return true;
        }
        foreach ($this->to as $to) {
            if (!$to->isAscii()) {
                return true;
            }
        }

        return false;
    }
}
