<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * Writes other names and other ids, outside the markers.
 *
 * @internal
 */
final readonly class Replace implements Message
{
    /** What is replaced, as a list of what is written and what is written in its place. */
    private SensitiveParameterValue $pairs;

    /** @param list<array{string, string}> $pairs */
    public function __construct(#[SensitiveParameter] array $pairs, private ?Given $ids)
    {
        $this->pairs = new SensitiveParameterValue($pairs);
    }

    public function text(#[SensitiveParameter] string $text): string
    {
        return Marked::outside($text, function (
            #[SensitiveParameter]
            string $piece,
        ): string {
            /** @var list<array{string, string}> $pairs */
            $pairs = $this->pairs->getValue();
            foreach ($pairs as [$from, $to]) {
                $piece = str_replace($from, $to, $piece);
            }

            return $this->ids?->renumbered($piece) ?? $piece;
        });
    }

    public function takes(string $name, #[SensitiveParameter] string $raw): bool
    {
        return false;
    }

    public function announces(string $name): bool
    {
        return false;
    }

    public function line(#[SensitiveParameter] string $text): string
    {
        return $this->text($text);
    }

    public function header(string $name, #[SensitiveParameter] string $value): string
    {
        return $this->text($value);
    }
}
