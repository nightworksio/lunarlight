<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use JsonSerializable;
use LogicException;
use SensitiveParameter;
use Stringable;

/**
 * A text the {@see Gate} found no secret in.
 *
 * Only a gate makes one, so a type that holds its texts as `Checked` holds nothing that was not
 * checked. It is written, as a string and as JSON, as the text, and it is not unserialised: a
 * serialised text could say anything.
 */
final readonly class Checked implements JsonSerializable, Stringable
{
    private function __construct(
        /** The text. */
        #[SensitiveParameter]
        public string $text,
    ) {}

    public function __toString(): string
    {
        return $this->text;
    }

    public function jsonSerialize(): string
    {
        return $this->text;
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a checked text is not unserialised: a gate makes it');
    }
}
