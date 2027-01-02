<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Sse;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Sse\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class SsePrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Sse\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            Sse\SseError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Sse\Frame()->id(self::SECRET . "\n")),
                self::SHOWN,
            ],
            Sse\Limits::class => [static fn(): object => new Sse\Limits()],
            Sse\Event::class => [
                static fn(): object => new Sse\Parser()->feed("id: 1\ndata: " . self::SECRET . "\n\n")[0],
                self::SHOWN,
            ],
            Sse\Reconnect::class => [static fn(): object => Sse\Reconnect::resuming('7'), self::SHOWN],
            Sse\Parser::class => [
                static function (): object {
                    $parser = new Sse\Parser();
                    $parser->feed("data: " . self::SECRET . "\n");

                    return $parser;
                },
                self::SHOWN,
            ],
            Sse\Frame::class => [
                static fn(): object => Sse\Frame::message(self::SECRET)->comment(self::SECRET)->id('7'),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }
}
