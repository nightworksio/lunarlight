<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A key of a mapping.
 *
 * A key is text: what its scalar says, whether or not it is written in quotes. `1`, `true` and `~`
 * are the keys `"1"`, `"true"` and `"~"`, and a key written as nothing at all is the empty one. Two
 * keys are the same key when they say the same text.
 */
final readonly class Key
{
    private SensitiveParameterValue $name;

    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        string $name,
        /** Where the key starts, in bytes from the start of the text. */
        public int $at,
    ) {
        $this->name = new SensitiveParameterValue($name);
    }

    /** What the key says. */
    public function name(): string
    {
        /** @var string */
        return $this->name->getValue();
    }

    /** @return array{at: int, name_bytes: int} */
    public function __debugInfo(): array
    {
        return ['at' => $this->at, 'name_bytes' => \strlen($this->name())];
    }
}
