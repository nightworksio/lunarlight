<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Refusing;
use Lunarlight\Yaml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Yaml\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class YamlNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a text that is not YAML' => [static fn(): mixed => Yaml\Yaml::read('[' . self::SECRET)],
            'a key written twice' => [
                static fn(): mixed => Yaml\Yaml::read(self::SECRET . ": 1\n" . self::SECRET . ": 2\n"),
            ],
            'an edit at no path' => [
                static function (): mixed {
                    Yaml\Edit::read(self::SECRET . ': 1')->set([self::SECRET, self::SECRET], self::SECRET);

                    return null;
                },
            ],
            'a value written with a tag where none is taken' => [
                static function (): mixed {
                    Yaml\Edit::read('a: 1')->put(['a'], Yaml\Tree::sequence([
                        Yaml\Tree::tagged('!secret', self::SECRET),
                    ]));

                    return null;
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
