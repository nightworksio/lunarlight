<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\JsonLd\Block;
use Lunarlight\JsonLd\Duration as JsonLdDuration;
use Lunarlight\JsonLd\DurationError;
use Lunarlight\JsonLd\Limits as JsonLdLimits;
use Lunarlight\JsonLd\Node;
use Lunarlight\JsonLd\Options as JsonLdOptions;
use Lunarlight\JsonLd\Page;
use Lunarlight\JsonLd\Script;
use Lunarlight\JsonLd\Skipped;
use Lunarlight\JsonLd\Stop;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\JsonLd\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class JsonLdPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\JsonLd\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // A page is public, and what is read of it is told by methods alone, so that a
            // dump shows where a block and a node are and not what they say. A refusal shows nothing
            // of what it refused; a script that is no JSON is refused with json's JsonError, below.
            JsonLdLimits::class => [static fn(): object => new JsonLdLimits()],
            JsonLdOptions::class => [static fn(): object => new JsonLdOptions(), self::SHOWN],
            Page::class => [static fn(): object => self::page(), self::SHOWN],
            Block::class => [static fn(): object => self::page()->blocks[0], self::SHOWN],
            Skipped::class => [static fn(): object => self::page()->skipped()[0], self::SHOWN],
            Stop::class => [static fn(): object => Printing::present(self::page()->stop), self::SHOWN],
            Node::class => [static fn(): object => self::page()->nodes()[0], self::SHOWN],
            JsonLdDuration::class => [static fn(): object => JsonLdDuration::read('PT1S'), self::SHOWN],
            DurationError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => JsonLdDuration::read(self::SECRET)),
                self::SHOWN,
            ],
            Script::class => [null, self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /**
     * A page whose one block names a person by a credential, a second that is no JSON for one, and
     * a tag it ends in, so that it holds a block, a node, a block skipped and a stop.
     */
    private static function page(): Page
    {
        $open = '<script type="application/ld+json">';

        return Page::read(
            $open . '{"@type":"Person","email":"' . self::SECRET . '"}</script>'
                . $open . '{"' . self::SECRET . '"}</script><p',
        );
    }
}
