<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Carried;
use Lunarlight\Ip\IpError;
use Lunarlight\Ip\Range as IpRange;
use Lunarlight\Ip\Special;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Ip\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class IpPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Ip\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Address::class => [static fn(): object => Address::read('192.0.2.1'), self::SHOWN],
            Carried::class => [
                static fn(): object => Printing::present(Address::read('::ffff:192.0.2.1')->carried()),
                self::SHOWN,
            ],
            Special::class => [static fn(): object => Address::read('10.1.2.3')->special()[0], self::SHOWN],
            IpRange::class => [static fn(): object => IpRange::read('192.0.2.0/24'), self::SHOWN],
            IpError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Address::read(self::SECRET)),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }
}
