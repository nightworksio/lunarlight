<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Closure;
use Lunarlight\Cassette\Internal\Rewrite;
use SensitiveParameter;

/**
 * Writes `secret` as `"SE"`, 17 as 18 and 99 as `?`, takes a token and announces a password, and
 * remembers each text it was asked about.
 */
final class Shouting implements Rewrite
{
    /** @var list<string> */
    public array $asked = [];

    /** @param ?Closure(string): string $text what a text becomes in place of the shouting */
    public function __construct(private readonly ?Closure $text = null) {}

    public function text(#[SensitiveParameter] string $text): string
    {
        $this->asked[] = $text;

        return $this->text === null
            ? str_replace(['secret', '17', '99'], ['"SE"', '18', '?'], $text)
            : ($this->text)($text);
    }

    public function takes(string $name, #[SensitiveParameter] string $raw): bool
    {
        return $name === 'token' && trim($raw) !== '0';
    }

    public function announces(string $name): bool
    {
        return $name === 'password';
    }
}
