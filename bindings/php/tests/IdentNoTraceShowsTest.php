<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Ident;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * No refusal of `Lunarlight\Ident\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class IdentNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a text that is no GTIN' => [static fn(): mixed => Ident\Gtin::read(self::SECRET)],
            'a text that is no IBAN' => [static fn(): mixed => Ident\Iban::read('NL' . self::SECRET)],
            'a text that is no KvK number' => [static fn(): mixed => Ident\Kvk::read(self::SECRET)],
            'a text that is no postcode' => [static fn(): mixed => Ident\Postcode::read(self::SECRET)],
            'a text that is no VAT number' => [static fn(): mixed => Ident\Vat::read('NL' . self::SECRET)],
            'a text that is no VAT number of its country' => [
                static fn(): mixed => Ident\Vat::readIn(Ident\Country::Netherlands, self::SECRET),
            ],
            'a text that is no phone number' => [static fn(): mixed => Ident\Phone::read('+' . self::SECRET)],
            'a text that is no phone number where it is read' => [
                static fn(): mixed => Ident\Phone::readIn(
                    self::SECRET,
                    Ident\Dialling::of(31) ?? throw new RuntimeException('a plan'),
                ),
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
