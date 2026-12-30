<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Config;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Config\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class ConfigNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a .env file with no such key' => [
                static function (): void {
                    Config\Dotenv::read('')->set('A', self::SECRET);
                },
            ],
            'a PHP file that is none' => [static fn(): mixed => Config\Php::read(self::SECRET)],
            'a file its format refuses' => [
                static fn(): mixed => Config\Path::get(Config\Format::Json, self::SECRET, ['a']),
            ],
            'a value a file has no place for' => [
                static fn(): mixed => Config\Path::set(Config\Format::Dotenv, '', ['a', 'b'], self::SECRET),
            ],
            'a region\'s body that ends it' => [
                static fn(): mixed => new Config\Regions('> ', '< ')->put('', 'x', '< ' . self::SECRET),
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
