<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Spelling;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;

/**
 * No refusal of `Lunarlight\Redact\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class RedactNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a known value in a list that has no text' => [
                static fn(): mixed => new Redactor(new Rules(
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    known: ['token' => [self::SECRET, (object) ['token' => self::SECRET]]],
                )),
            ],
            'a secret of a gate that is not UTF-8' => [static fn(): mixed => new Gate([self::SECRET, "\xFF"])],
            'a value that is no JSON' => [
                static fn(): mixed => new Alike(true, [32], true)->difference(self::SECRET, "\xFF"),
            ],
            'a learned secret that is not UTF-8' => [
                static function (): void {
                    new Learned(8, new Rules(known: [self::SECRET]))->keep(Secret::of(self::SECRET . "\xFF"));
                },
            ],
            'values learned of no shortest' => [static fn(): mixed => new Learned(0, new Rules(known: [self::SECRET]))],
            'a learned secret kept until no date' => [
                static function (): void {
                    $learned = new Learned(8, new Rules(known: [self::SECRET]));
                    // @phpstan-ignore argument.type (a time that is none, on purpose, to be refused)
                    $learned->keepUntil(new Secret(self::SECRET), new stdClass());
                },
            ],
            'a spelling there is not' => [static fn(): mixed => Spelling::of('nothing', self::SECRET)],
            'a value handed that is not UTF-8' => [
                static fn(): mixed => new Rules(handed: [self::SECRET . "\xFF"]),
            ],
            'a known value that has no text' => [
                static fn(): mixed => new Redactor(
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    new Rules(known: [self::SECRET => (object) ['token' => self::SECRET]]),
                ),
            ],
            'a text with a secret in it' => [static fn(): mixed => new Gate([self::SECRET])->check(self::SECRET)],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
