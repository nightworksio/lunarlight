<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Closure;
use SensitiveParameter;

/**
 * A statement line, field 61, read. The field packs a movement into one line without separators:
 * `2602050205C11,67NTRF150034222143//BANKREF`, which is a value date, an optional entry date, the
 * direction, the amount, a transaction type, the customer's reference and after `//` the bank's.
 * A second line may add supplementary details.
 *
 * @internal
 */
final readonly class Mt940Line
{
    /** Why a line cannot be read, where it is its shape and no flaw of a value in it. */
    public const string SHAPE = 'shape';

    /** The longest customer's reference: the SEPA end-to-end reference Dutch banks put there. */
    private const int CUSTOMER_REFERENCE = 34;

    private const int BANK_REFERENCE = 16;

    private const int SUPPLEMENTARY = 34;

    /** @param string $status `C`, `D`, `RC` or `RD` */
    private function __construct(
        #[SensitiveParameter]
        public string $value,
        #[SensitiveParameter]
        public ?string $entry,
        #[SensitiveParameter]
        public string $status,
        public Money $amount,
        public ?string $kind,
        #[SensitiveParameter]
        public ?string $customer,
        #[SensitiveParameter]
        public ?string $bank,
        #[SensitiveParameter]
        public ?string $supplementary,
    ) {}

    /** The line `content` writes, its amount in `currency` and its years around `around`. */
    public static function parse(
        #[SensitiveParameter]
        string $content,
        #[SensitiveParameter]
        string $currency,
        int $around,
    ): self|Flaw|string {
        $rest = new Mt940Rest(Text::trim($content));
        $digit = static fn(
            #[SensitiveParameter]
            string $glyph,
        ): bool => \strlen($glyph) === 1 && strspn($glyph, '0123456789') === 1;
        $capital = static fn(
            #[SensitiveParameter]
            string $glyph,
        ): bool => \strlen($glyph) === 1
            && strspn($glyph, 'ABCDEFGHIJKLMNOPQRSTUVWXYZ') === 1;
        $valueDigits = $rest->exactly(6, $digit);
        if ($valueDigits === null) {
            return self::SHAPE;
        }
        $entryDigits = $rest->exactly(4, $digit);
        $direction = self::status($rest);
        if ($direction === null) {
            return self::SHAPE;
        }
        // The funds code: the third letter of the currency, where the bank repeats it.
        $rest->exactly(1, $capital);
        $whole = $rest->upTo(\PHP_INT_MAX, $digit);
        $fraction = $rest->skip(',') ? $rest->upTo(3, $digit) : '';
        if ($whole === '') {
            return self::SHAPE;
        }
        $type = self::kind($rest, $digit, $capital);
        $customer = $rest->upTo(
            self::CUSTOMER_REFERENCE,
            static fn(#[SensitiveParameter] string $glyph): bool => $glyph !== '/' && $glyph !== "\n",
        );
        $bank = $rest->skip('//') ? $rest->upTo(
            self::BANK_REFERENCE,
            static fn(#[SensitiveParameter] string $glyph): bool => $glyph !== "\n",
        ) : '';
        $supplementary = $rest->skip("\n") ? $rest->upTo(
            self::SUPPLEMENTARY,
            static fn(#[SensitiveParameter] string $glyph): bool => $glyph !== "\n",
        ) : '';
        if (!$rest->done()) {
            return self::SHAPE;
        }
        $value = Day::swift($valueDigits, $around);
        if ($value instanceof Flaw) {
            return $value;
        }
        $entry = $entryDigits === null ? null : self::entryDate($entryDigits, $value);
        if ($entry instanceof Flaw) {
            return $entry;
        }
        $read = Amount::swift("{$whole},{$fraction}", $currency);
        if ($read instanceof Flaw) {
            return $read;
        }

        return new self(
            $value,
            $entry,
            $direction[0],
            $read->directed($direction[1]),
            $type === null ? null : Text::stated($type),
            Text::stated($customer),
            Text::stated($bank),
            Text::stated($supplementary),
        );
    }

    /**
     * The status of the line and whether it is a debit: a reversal of a credit is one.
     *
     * @return ?array{string, bool}
     */
    private static function status(Mt940Rest $rest): ?array
    {
        foreach ([['RC', true], ['RD', false], ['C', false], ['D', true]] as $status) {
            if ($rest->skip($status[0])) {
                return $status;
            }
        }

        return null;
    }

    /**
     * The transaction type, a capital and three capitals, digits or spaces, where it is there.
     *
     * @param Closure(string): bool $digit
     * @param Closure(string): bool $capital
     */
    private static function kind(Mt940Rest $rest, Closure $digit, Closure $capital): ?string
    {
        $ahead = clone $rest;
        if ($ahead->exactly(1, $capital) === null) {
            return null;
        }
        if (
            $ahead->exactly(
                3,
                static fn(
                    #[SensitiveParameter]
                    string $glyph,
                ): bool => $capital($glyph) || $digit($glyph) || $glyph === ' ',
            ) === null
        ) {
            return null;
        }

        return $rest->exactly(4, static fn(): bool => true);
    }

    /** The entry date `MMDD`, in the year that puts it nearest its value date. */
    private static function entryDate(
        #[SensitiveParameter]
        string $digits,
        #[SensitiveParameter]
        string $value,
    ): string|Flaw {
        [$month, $day] = [(int) substr($digits, 0, 2), (int) substr($digits, 2)];
        [$year, $valueMonth] = Day::parts($value);

        return Day::of($year + Day::entryYearOffset($month, $valueMonth), $month, $day);
    }
}
