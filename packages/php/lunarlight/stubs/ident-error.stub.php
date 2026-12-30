<?php

// The refusal ext-lunarlight registers for `ident`, the identifiers it names and its reasons, as PHP
// declares them, for an analysis and for an editor, under `Lunarlight\Ident\`. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ident {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;

    /** What is wrong with a text, in the order the checks are made, by the name it has in every language. */
    enum Reason: string
    {
        /** The text is longer than any identifier is written, and was not read. */
        case TooLong = 'too_long';

        /** A character is neither a space, a separator nor one the identifier is written with. */
        case Character = 'character';

        /** The text holds nothing but spaces and separators. */
        case Empty = 'empty';

        /** Its country's code is not one that has such an identifier. */
        case Country = 'country';

        /** It has more or fewer characters than one of its kind, or of its country, has. */
        case Length = 'length';

        /** A character is not of the kind its place takes. */
        case Form = 'form';

        /** A part of it is one that is never given out. */
        case Unissued = 'unissued';

        /** Its check digits do not hold. */
        case Check = 'check';

        /** A phone number is not written in international form, and is no national number where it is read. */
        case National = 'national';

        /** What is wrong, without which identifier, in the crate's words. */
        public function says(): string
        {
        }
    }

    /** The identifiers the component reads, each by the name it has in every language. */
    enum Scheme: string
    {
        /** A GS1 Global Trade Item Number, the digits under a barcode. */
        case Gtin = 'gtin';

        /** An International Bank Account Number, ISO 13616. */
        case Iban = 'iban';

        /** The VAT identification number of an EU member state, or of Northern Ireland. */
        case Vat = 'vat';

        /** The number the Dutch Chamber of Commerce gives a business. */
        case Kvk = 'kvk';

        /** A Dutch postcode. */
        case Postcode = 'postcode';

        /** A phone number, ITU-T E.164. */
        case Phone = 'phone';

        /** What one is called in a sentence: `an IBAN`, `a Dutch postcode`. */
        public function says(): string
        {
        }

        /** What one is called after "the": `IBAN`, `VAT number`. */
        public function called(): string
        {
        }
    }

    /**
     * Why a text is not the identifier it was read as, `not an IBAN: its check digits do not hold`:
     * the identifier and the kind of fault, and nothing else. It holds nothing of the text, as an
     * account, a phone number and a sole trader's VAT number are a person's data, so it may be
     * printed wherever the text may not. Only the extension makes one. Where the extension carries
     * `problem`, it explains itself as the problem its reader sees.
     */
    final class IdentError extends RuntimeException implements Explain, Refusal
    {
        /** The identifier the text was read as. */
        public readonly Scheme $scheme;

        /** What is wrong. */
        public readonly Reason $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }
}
