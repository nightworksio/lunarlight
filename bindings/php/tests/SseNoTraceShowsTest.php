<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Sse;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Sse\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class SseNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'an event id that breaks its line' => [static fn(): mixed => new Sse\Frame()->id(self::SECRET . "\n")],
            'an event id no header carries' => [static fn(): mixed => Sse\Reconnect::resuming(self::SECRET . ' ')],
            'a stream past its limit' => [
                static fn(): mixed => new Sse\Parser(new Sse\Limits()->line(4))->feed('data: ' . self::SECRET . "\n"),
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
