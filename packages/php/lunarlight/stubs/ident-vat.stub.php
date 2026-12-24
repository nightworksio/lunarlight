<?php

// The VAT numbers ext-lunarlight registers for `ident` and the countries that give them, as PHP
// declares them, for an analysis and for an editor, under `Lunarlight\Ident\`. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ident {
    use SensitiveParameter;
    use Stringable;

    /**
     * A country whose VAT numbers the EU's VIES system answers for: the 27 member states and
     * Northern Ireland, each of the prefix its numbers start with, which is ISO 3166-1's code but in
     * two places: Greece's is `EL`, and Northern Ireland's `XI`.
     */
    enum Country: string
    {
        case Austria = 'AT';
        case Belgium = 'BE';
        case Bulgaria = 'BG';
        case Cyprus = 'CY';
        case Czechia = 'CZ';
        case Germany = 'DE';
        case Denmark = 'DK';
        case Estonia = 'EE';

        /** `EL`, and `GR` in ISO 3166. */
        case Greece = 'EL';

        case Spain = 'ES';
        case Finland = 'FI';
        case France = 'FR';
        case Croatia = 'HR';
        case Hungary = 'HU';
        case Ireland = 'IE';
        case Italy = 'IT';
        case Lithuania = 'LT';
        case Luxembourg = 'LU';
        case Latvia = 'LV';
        case Malta = 'MT';
        case Netherlands = 'NL';
        case Poland = 'PL';
        case Portugal = 'PT';
        case Romania = 'RO';
        case Sweden = 'SE';
        case Slovenia = 'SI';
        case Slovakia = 'SK';

        /** `XI`, and part of `GB` in ISO 3166. */
        case NorthernIreland = 'XI';

        /** The country's code in ISO 3166-1, as an address writes it: `GR` for Greece, `GB` for Northern Ireland. */
        public function iso(): string
        {
        }
    }

    /**
     * A VAT identification number of an EU member state, or of Northern Ireland, held to the check its
     * own state gives its numbers, written as VIES takes one: the country's prefix and the number, in
     * capitals, `NL000099998B57`. A number that passes is one its state could have given out; whether
     * it has, only VIES says. Only {@see Vat::read()} and {@see Vat::readIn()} make one.
     */
    final class Vat implements Stringable
    {
        /** The whole number, its prefix first: `NL000099998B57`. */
        public readonly string $text;

        /** The country that gave it. */
        public readonly Country $country;

        /** The number after its prefix: `000099998B57`. */
        public readonly string $number;

        private function __construct()
        {
        }

        /**
         * The VAT number `text` writes, its country's prefix first, in either case and with any
         * spaces, hyphens and dots. A Greek number written with `GR` is read as Greece's and written
         * with `EL`.
         *
         * @throws IdentError where it does not start with a country's prefix, or is no number of that
         *                    country by its length, its form, the parts it gives out or its check
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The VAT number of `country` that `text` writes, with its prefix or without it: what a form
         * that asks for the country beside the number is given. A Greek one may start with `EL` or
         * `GR`.
         *
         * @throws IdentError where it is no number of `country`
         */
        public static function readIn(Country $country, #[SensitiveParameter] string $text): self
        {
        }

        /** The country whose VAT numbers start with `prefix`, in either case: `EL` and not `GR` for Greece. */
        public static function countryOfPrefix(string $prefix): ?Country
        {
        }

        /**
         * The country of the ISO 3166-1 code `code`, in either case, as an address names it: `GR` for
         * Greece. `GB` is no country here: Northern Ireland is told by its numbers' `XI`.
         */
        public static function countryOfIso(string $code): ?Country
        {
        }

        /** The whole number, its prefix first. */
        public function __toString(): string
        {
        }
    }
}
