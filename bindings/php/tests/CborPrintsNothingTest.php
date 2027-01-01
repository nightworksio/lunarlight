<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Cbor\CborError;
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Entries;
use Lunarlight\Cbor\Integer;
use Lunarlight\Cbor\Item;
use Lunarlight\Cbor\Limits;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Cbor\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class CborPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Cbor\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            CborError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Document::read(self::cbor() . "\x00")),
                self::SHOWN,
            ],
            Limits::class => [static fn(): object => new Limits()],
            Document::class => [static fn(): object => Document::read(self::cbor()), self::SHOWN],
            Item::class => [static fn(): object => Document::read(self::cbor())->root(), self::SHOWN],
            Entries::class => [
                static fn(): object => Printing::present(
                    Document::read("\xA1" . self::cbor() . self::cbor())->root()->map(),
                ),
                self::SHOWN,
            ],
            Integer::class => [
                static fn(): object => Printing::present(Document::read("\x00")->root()->integer()),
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

    /** {@see self::SECRET} as a CBOR text: its head, a text of its length, and its bytes. */
    private static function cbor(): string
    {
        return \chr(0x60 + \strlen(self::SECRET)) . self::SECRET;
    }
}
