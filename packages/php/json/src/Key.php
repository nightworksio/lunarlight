<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;

/** The key of a member: what it says, and the bytes it stands at, its quotes included. */
final readonly class Key
{
    /** @param array{int, int} $span */
    public function __construct(#[SensitiveParameter] public string $name, #[SensitiveParameter] public array $span) {}

    /** What it says, its escapes undone. */
    public function name(): string
    {
        return $this->name;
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
