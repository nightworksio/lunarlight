<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A message as written, and the envelope it is sent in.
 *
 * A dump shows how long the message is and its envelope, never what it says: the message is held
 * in a `SensitiveParameterValue`, so neither `var_export`, a cast to an array nor `json_encode`
 * reads it, and a written message is not serialised.
 */
final readonly class Written
{
    /** The message, out of every dump's reach. */
    private SensitiveParameterValue $text;

    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        string $text,
        /** Its envelope: its sender's address, and every recipient's, `bcc` among them. */
        public Envelope $envelope,
    ) {
        $this->text = new SensitiveParameterValue($text);
    }

    /** The message, as it is sent. */
    public function text(): string
    {
        /** @var string */
        return $this->text->getValue();
    }

    /** @return array{bytes: int, envelope: Envelope} how long the message is and its envelope, never what it says */
    public function __debugInfo(): array
    {
        return ['bytes' => \strlen($this->text()), 'envelope' => $this->envelope];
    }
}
