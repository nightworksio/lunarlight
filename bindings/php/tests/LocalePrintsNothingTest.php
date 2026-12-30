<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Locale\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class LocalePrintsNothingTest extends TestCase
{
    /** What no printing may show of the made-up credential: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Locale\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            TagError::class => [static fn(): object => new TagError(Fault::Malformed, 'x'), self::SHOWN],
            Tag::class => [static fn(): object => Tag::parse('en-US'), self::SHOWN],
            Range::class => [static fn(): object => Range::parse('en'), self::SHOWN],
            Languages::class => [null, self::SHOWN],
            AcceptLanguage::class => [static fn(): object => AcceptLanguage::read('en, nl;q=0.5'), self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }
}
