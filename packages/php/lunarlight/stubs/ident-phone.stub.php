<?php

// The phone numbers ext-lunarlight registers for `ident` and how a country dials them, as PHP
// declares them, for an analysis and for an editor, under `Lunarlight\Ident\`. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ident {
    use SensitiveParameter;
    use Stringable;

    /**
     * How numbers are dialled in the country a number was written in: its calling code, the trunk
     * prefix dialled before a number within it, and the exit prefix dialled before one abroad, the
     * three things a number written for a person of that country leaves out. Only
     * {@see Dialling::of()} and what it answers make one.
     */
    final class Dialling
    {
        /** The trunk prefix ITU-T recommends and most countries dial. */
        public const string TRUNK = '0';

        /** The exit prefix ITU-T recommends and most countries dial. */
        public const string EXIT = '00';

        /** The most digits a prefix has: Australia's exit prefix, `0011`, is as long as one is. */
        public const int MOST_PREFIX_DIGITS = 4;

        /** The country's calling code. */
        public readonly int $code;

        /** The trunk prefix, empty where the country dials none. */
        public readonly string $trunk;

        /** The exit prefix. */
        public readonly string $exit;

        private function __construct()
        {
        }

        /**
         * Dialling in the country of calling code `code`, from 1 to 999, with a trunk prefix of
         * {@see Dialling::TRUNK} and an exit prefix of {@see Dialling::EXIT}, or null for a code
         * outside them.
         */
        public static function of(int $code): ?self
        {
        }

        /**
         * The same, with the trunk prefix `prefix`: up to {@see Dialling::MOST_PREFIX_DIGITS} digits,
         * or nothing for a country that dials none, as Italy and Spain do; null for any other.
         */
        public function withTrunk(string $prefix): ?self
        {
        }

        /**
         * The same, with the exit prefix `prefix`: one to {@see Dialling::MOST_PREFIX_DIGITS} digits,
         * as North America's `011`; null for any other.
         */
        public function withExit(string $prefix): ?self
        {
        }
    }

    /**
     * A phone number in ITU-T E.164's international form, `+31612345678`, read without any country's
     * numbering plan: digits after a `+`, the first of them not a zero, from
     * {@see Phone::LEAST_DIGITS} to {@see Phone::MOST_DIGITS} of them. Whether it is given out, or
     * long enough for its country, only that country's plan says. Only {@see Phone::read()} and
     * {@see Phone::readIn()} make one.
     */
    final class Phone implements Stringable
    {
        /** The fewest digits a number has, its calling code among them. */
        public const int LEAST_DIGITS = 7;

        /** The most digits a number has, its calling code among them, as E.164 bounds them. */
        public const int MOST_DIGITS = 15;

        /**
         * The trunk digit written inside an international number, `+31 (0)6 …`, which a caller from
         * abroad does not dial.
         */
        public const string TRUNK_DIGIT = '(0)';

        /** Its international form: `+31612345678`. */
        public readonly string $text;

        /**
         * Its digits without the `+`, `31612345678`: what a service that matches people by a hash of
         * their number hashes.
         */
        public readonly string $digits;

        private function __construct()
        {
        }

        /**
         * The number `text` writes in international form, `+` and its digits, with any spaces, hyphens,
         * dots, brackets and slashes between them; a {@see Phone::TRUNK_DIGIT} in it is left out.
         *
         * @throws IdentError where it holds anything else, is not in international form, starts its
         *                    digits with a zero, or has fewer or more digits than a number has
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The number `text` writes, as it is written in the country `plan` dials in: in international
         * form, after `+` or after the exit prefix, or as a number within the country, after its
         * trunk prefix or, where it dials none, as it is.
         *
         * @throws IdentError as {@see Phone::read()} throws one, and where a number not in
         *                    international form does not start with the trunk prefix
         */
        public static function readIn(#[SensitiveParameter] string $text, Dialling $plan): self
        {
        }

        /**
         * What a person writes between the digits of a phone number, beside a space and the
         * separators every identifier is read past.
         *
         * @return list<string>
         */
        public static function separators(): array
        {
        }

        /**
         * The digits dialled for it in `plan`'s country: its trunk prefix and the number within the
         * country where it is of that country, `0612345678`, and its exit prefix and every digit
         * where it is of another, `0032470123456`.
         */
        public function dialledFrom(Dialling $plan): string
        {
        }

        /** Its international form. */
        public function __toString(): string
        {
        }
    }
}
