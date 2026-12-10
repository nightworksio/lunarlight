<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * The key of a member: what it says, and the bytes it stands at, its quotes included.
 *
 * What it says is held in a `SensitiveParameterValue` and read through {@see Key::name()}, so
 * neither `var_export`, a cast to an array nor `json_encode` reads it, and a key is not serialised.
 */
final readonly class Key
{
    /** What it says, out of every dump's reach. */
    private SensitiveParameterValue $name;

    /** @param array{int, int} $span */
    public function __construct(#[SensitiveParameter] string $name, #[SensitiveParameter] public array $span)
    {
        $this->name = new SensitiveParameterValue($name);
    }

    /** What it says, its escapes undone. */
    public function name(): string
    {
        /** @var string */
        return $this->name->getValue();
    }

    /**
     * Where it is written, never what it says: an object may be keyed by a token.
     *
     * @return array{span: array{int, int}}
     */
    public function __debugInfo(): array
    {
        return ['span' => $this->span];
    }
}
