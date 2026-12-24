<?php

// The identifiers ext-lunarlight registers for `ident` that are read whole, a GTIN, an IBAN, a KvK
// number and a Dutch postcode, as PHP declares them, for an analysis and for an editor, under
// `Lunarlight\Ident\`. A plain value is a `readonly` property, which the extension serves by a
// getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ident {
    use SensitiveParameter;
    use Stringable;

    /**
     * The kinds of number GS1 keeps out of open trade, for a store or a company to give its own
     * items, which name no item outside it, by the name each has in every language.
     */
    enum Restricted: string
    {
        /** Within a region: prefixes `02` and `20` to `29`. */
        case Region = 'region';

        /** Within one company: prefix `04`, and a GTIN-8's `0` and `2`. */
        case Company = 'company';
    }

    /**
     * A GS1 Global Trade Item Number: the 8, 12, 13 or 14 digits under a trade item's barcode, its
     * last digit the check of the others, written at the length it was given in. Only
     * {@see Gtin::read()} makes one.
     */
    final class Gtin implements Stringable
    {
        /** Its digits, at the length it was given in. */
        public readonly string $text;

        private function __construct()
        {
        }

        /**
         * The GTIN `text` writes, its spaces, hyphens and dots left out.
         *
         * @throws IdentError where it holds anything but digits and those, has none, is none of
         *                    {@see Gtin::lengths()} long, or its check digit does not hold
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The lengths a GTIN has: GTIN-8, GTIN-12 (UPC-A), GTIN-13 (EAN-13) and GTIN-14.
         *
         * @return list<int>
         */
        public static function lengths(): array
        {
        }

        /** Its 14 digits, left-padded with zeros: the form GS1 keeps every GTIN in. */
        public function fourteen(): string
        {
        }

        /** Whether GS1 keeps it out of open trade, and for whom: null for a number that may name an item anywhere. */
        public function restricted(): ?Restricted
        {
        }

        /** Its digits, at the length it was given in. */
        public function __toString(): string
        {
        }
    }

    /**
     * An International Bank Account Number, by ISO 13616: its country's length in SWIFT's IBAN
     * Registry and MOD 97-10, in the electronic form, capitals without spaces. Only
     * {@see Iban::read()} makes one.
     */
    final class Iban implements Stringable
    {
        /** Its electronic form: capitals, no spaces. */
        public readonly string $text;

        /** The code of its country, ISO 3166-1's: `NL`. */
        public readonly string $country;

        /** The account in its country's own form, after the country and the check digits. */
        public readonly string $bban;

        private function __construct()
        {
        }

        /**
         * The IBAN `text` writes, in either case, its spaces, hyphens and dots left out.
         *
         * @throws IdentError where it holds anything but letters, digits and those, has none, names a
         *                    country without IBANs, is not that country's length, or its check does
         *                    not hold
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The length of an IBAN in each country that has one, by the country's code, in the order of
         * the codes: SWIFT's IBAN Registry.
         *
         * @return array<string, int>
         */
        public static function lengths(): array
        {
        }

        /** Its print form, groups of four with a space between them: `NL91 ABNA 0417 1643 00`. */
        public function printed(): string
        {
        }

        /** Its electronic form. */
        public function __toString(): string
        {
        }
    }

    /**
     * The eight digits the Dutch Chamber of Commerce gives a business it registers, a leading zero
     * kept. Only {@see Kvk::read()} makes one.
     */
    final class Kvk implements Stringable
    {
        /** Its eight digits. */
        public readonly string $text;

        private function __construct()
        {
        }

        /**
         * The Chamber of Commerce number `text` writes, its spaces, hyphens and dots left out.
         *
         * @throws IdentError where it holds anything but digits and those, holds none, or is not
         *                    eight digits
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /** Its eight digits. */
        public function __toString(): string
        {
        }
    }

    /**
     * A Dutch postcode, four digits, the first of them not a zero, and two capitals, written as the
     * Dutch post writes one: `2601 DC`. Only {@see Postcode::read()} makes one.
     */
    final class Postcode implements Stringable
    {
        /** Its digits and its letters with one space between them: `2601 DC`. */
        public readonly string $text;

        /** Its four digits, which say the town and the part of it: `2601`. */
        public readonly string $digits;

        /** Its two letters, which say the street within it: `DC`. */
        public readonly string $letters;

        private function __construct()
        {
        }

        /**
         * The postcode `text` writes, in either case, its spaces, hyphens and dots left out.
         *
         * @throws IdentError where it is not four digits and two letters, starts with a zero, or ends
         *                    in letters never given out
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The pairs of letters the Dutch post never gives a postcode.
         *
         * @return list<string>
         */
        public static function unissued(): array
        {
        }

        /** Its digits and its letters with one space between them. */
        public function __toString(): string
        {
        }
    }
}
