<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Ident;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Ident\` holds can be printed past what it is (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made, printed every way
 * PHP prints an object and refused by `serialize`. An identifier is no credential, and shows what
 * it is, as the crate's and the TypeScript package's do. A refusal says which identifier and what
 * is wrong with it, and nothing of the text, which may be an account or a phone number a person
 * mistyped. The numbers here are made up.
 */
final class IdentPrintsNothingTest extends TestCase
{
    /** An account mistyped: its check does not hold. */
    private const string MISTYPED = 'NL03ABNA0123456789';

    /**
     * Every class of ident the extension registers objects of, as {@see NothingPrintsTest::made()}
     * lists those of the other components.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            Ident\IdentError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Ident\Iban::read(self::MISTYPED)),
                self::MISTYPED,
            ],
            // An identifier shows what it is, and holds nothing of another.
            Ident\Iban::class => [static fn(): object => Ident\Iban::read('NL91ABNA0417164300'), self::MISTYPED],
            Ident\Phone::class => [static fn(): object => Ident\Phone::read('+31612345678'), self::MISTYPED],
            Ident\Vat::class => [static fn(): object => Ident\Vat::read('NL000099998B57'), self::MISTYPED],
            Ident\Gtin::class => [static fn(): object => Ident\Gtin::read('4006381333931'), self::MISTYPED],
            Ident\Kvk::class => [static fn(): object => Ident\Kvk::read('69599084'), self::MISTYPED],
            Ident\Postcode::class => [static fn(): object => Ident\Postcode::read('2601 DC'), self::MISTYPED],
            Ident\Dialling::class => [static fn(): object => self::plan(), self::MISTYPED],
            // What every identifier is read with, and the sums, have static members alone.
            Ident\Reading::class => [null, self::MISTYPED],
            Ident\Sums::class => [null, self::MISTYPED],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** How the Netherlands dials, which a phone number written there is read by. */
    private static function plan(): Ident\Dialling
    {
        return Ident\Dialling::of(31) ?? throw new RuntimeException('a plan');
    }
}
