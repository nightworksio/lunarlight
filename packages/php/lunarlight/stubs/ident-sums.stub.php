<?php

// What ext-lunarlight registers for `ident` that every identifier is read with, and the sums they
// are checked by, as PHP declares them, for an analysis and for an editor, under
// `Lunarlight\Ident\`. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ident {
    use SensitiveParameter;

    /**
     * What every identifier is read with: no more than {@see Reading::MOST_BYTES} bytes, and the
     * spaces and separators people write between its groups left out. It has static members alone.
     */
    final class Reading
    {
        /**
         * The longest text read, in bytes: the longest identifier is an IBAN of 34 characters, 42 with
         * a space between each group of four, so a text past this is no identifier however it is
         * spaced.
         */
        public const int MOST_BYTES = 64;

        private function __construct()
        {
        }

        /**
         * What is read as a space, wherever it stands: what a person types, what a paste from a cell
         * brings, and the no-break and thin spaces a document groups digits with.
         *
         * @return list<string>
         */
        public static function spaces(): array
        {
        }

        /**
         * What a person writes between the groups of an identifier, beside a space.
         *
         * @return list<string>
         */
        public static function separators(): array
        {
        }
    }

    /**
     * Two of the sums identifiers are checked by, open to a caller that checks a value of its own by
     * one, as a scanner does of a run of characters it finds, and the calendar the birth date a
     * personal number begins with is held to. Each answers the sum alone: a length, a country and
     * check digits that are given out are the reader's to check. It has static methods alone.
     */
    final class Sums
    {
        private function __construct()
        {
        }

        /**
         * Whether `digits` are nine ASCII digits that pass the 11-test of a Dutch citizen service
         * number and of a company's RSIN. Nine zeros pass the sum, and are no number anyone is given.
         */
        public static function elevenTest(#[SensitiveParameter] string $digits): bool
        {
        }

        /**
         * What is left modulo 97 of `characters` read as ISO 7064's MOD 97-10 reads them, a digit as
         * itself and a capital as the two digits of its place after the digits; null where one is
         * neither.
         */
        public static function mod97And10(#[SensitiveParameter] string $characters): ?int
        {
        }

        /**
         * Whether `day` of `month`, from 1 to 12, in `year` is a day of the Gregorian calendar, run
         * back past the year it was taken up in. A number below zero is of no day.
         */
        public static function realDate(int $year, int $month, int $day): bool
        {
        }
    }
}
