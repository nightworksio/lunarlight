<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Refusing;
use Lunarlight\Toml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Toml\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class TomlNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a TOML file that is none' => [static fn(): mixed => Toml\Toml::read('a = "' . self::SECRET)],
            'a TOML value set where there is none' => [
                static function (): void {
                    Toml\Toml::read('')->set([self::SECRET], Toml\Value::text(self::SECRET));
                },
            ],
            'a TOML key inserted twice' => [
                static function (): void {
                    Toml\Toml::read('a = 1')->insert([], 'a', Toml\Value::text(self::SECRET));
                },
            ],
            'a TOML setting a program refuses' => [
                static function (): void {
                    throw Toml\TomlError::setting('a = "' . self::SECRET . '"', ['a']);
                },
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
