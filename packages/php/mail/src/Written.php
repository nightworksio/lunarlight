<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use SensitiveParameter;

/** A message as written, and the envelope it is sent in. */
final readonly class Written
{
    /** @internal */
    public function __construct(
        /** The message. */
        #[SensitiveParameter]
        public string $text,
        /** Its envelope: its sender's address, and every recipient's, `bcc` among them. */
        public Envelope $envelope,
    ) {}

    /** @return array{bytes: int, envelope: Envelope} how long the message is and its envelope, never what it says */
    public function __debugInfo(): array
    {
        return ['bytes' => \strlen($this->text), 'envelope' => $this->envelope];
    }
}
