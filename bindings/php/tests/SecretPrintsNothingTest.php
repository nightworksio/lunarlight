<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\BoundError;
use Lunarlight\Secret\Carried as SecretCarried;
use Lunarlight\Secret\Misdirected;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Secret\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class SecretPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Secret\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // A binding, what is kept of a bound secret and a refusal hold a name and hosts and
            // no value, and a host that is refused, which may be a URL with a credential, is not said.
            BoundError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Bound(['https://user:' . self::SECRET . '@api.example/']),
                ),
                self::SHOWN,
            ],
            Bound::class => [static fn(): object => Bound::of(['api.example'])->overPlain(), self::SHOWN],
            SecretCarried::class => [static fn(): object => Printing::present(self::bound()->carried()), self::SHOWN],
            Misdirected::class => [
                static fn(): object => Printing::present(self::bound()->misdirected('evil.example', true)),
                self::SHOWN,
            ],
            Secret::class => [static fn(): object => Secret::named('WEBHOOK_SECRET', self::SECRET), self::SHOWN],
            SecretText::class => [
                static fn(): object => SecretText::of('Bot ')->andSecret(Secret::of(self::SECRET))->and('!'),
                self::SHOWN,
            ],
            Withholder::class => [static fn(): object => Withholder::standard(), self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /** A secret of the value {@see self::SECRET}, bound to one host. */
    private static function bound(): Secret
    {
        return Secret::named('WEBHOOK_SECRET', self::SECRET)->onlyTo(['api.example']);
    }
}
