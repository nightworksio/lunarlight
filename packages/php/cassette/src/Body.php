<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * The body of a request or a response: its bytes, or why it is not in the cassette.
 *
 * What issues a credential issues it here, so the bytes are held in a `SensitiveParameterValue`
 * and read through {@see Body::bytes()}: dumping a body, `var_export` and a cast to an array
 * among the ways, shows its length and nothing of what it says.
 */
final readonly class Body
{
    /** Every byte, in order, or null where the body is not in the cassette. Empty where there was no body. */
    private SensitiveParameterValue $bytes;

    private function __construct(
        #[SensitiveParameter]
        ?string $bytes,
        /** Whether scrubbing changed the bytes, so that a signature or a digest over them does not hold. */
        public bool $scrubbed,
        /** Why the body is not in the cassette, or null where it is. */
        public ?Omission $omitted,
    ) {
        $this->bytes = new SensitiveParameterValue($bytes);
    }

    /** The body `bytes`, as they were sent, or as scrubbing left them. */
    public static function of(#[SensitiveParameter] string $bytes, bool $scrubbed = false): self
    {
        return new self($bytes, $scrubbed, null);
    }

    /** A body that is not in the cassette, and why. */
    public static function omitted(Omission $why): self
    {
        return new self(null, false, $why);
    }

    /** Every byte, in order, or null where the body is not in the cassette. Empty where there was no body. */
    public function bytes(): ?string
    {
        /** @var ?string */
        return $this->bytes->getValue();
    }

    /** Whether `other` is the same body. */
    public function sameAs(self $other): bool
    {
        return $this->bytes() === $other->bytes() && $this->scrubbed === $other->scrubbed
            && $this->omitted === $other->omitted;
    }

    /** @return array{body: string} */
    public function __debugInfo(): array
    {
        $shown = $this->omitted !== null ? $this->omitted->value : \strlen((string) $this->bytes()) . ' bytes';

        return ['body' => $shown];
    }
}
