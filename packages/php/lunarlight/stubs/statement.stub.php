<?php

// The classes ext-lunarlight registers for `statement`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\Statement\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Statement {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use SensitiveParameter;
    use UnexpectedValueException;
    use ValueError;

    /** A format this component reads, by the name it has in every language. */
    enum Format: string
    {
        /** CAMT.052, the account report during the day. */
        case Camt052 = 'camt052';

        /** CAMT.053, the statement of a day. */
        case Camt053 = 'camt053';

        /** CAMT.054, the notification of single bookings. */
        case Camt054 = 'camt054';

        /** MT940, the SWIFT customer statement. */
        case Mt940 = 'mt940';

        /** CODA, the coded statement of Belgian banks. */
        case Coda = 'coda';

        /** The activity export of a PayPal account. */
        case PaypalCsv = 'paypal-csv';

        /** The CSV export of ASN Bank. */
        case AsnCsv = 'asn-csv';

        /** The CSV export of ING in the Netherlands. */
        case IngNlCsv = 'ing-nl-csv';

        /** The CSV export of N26. */
        case N26Csv = 'n26-csv';

        /** The CSV export of Revolut. */
        case RevolutCsv = 'revolut-csv';

        /**
         * The format `name` names, for a caller that is handed a format by its name. Unlike `from()`,
         * it refuses a name there is not in the words every language refuses it in.
         *
         * @throws ValueError for a format there is not
         */
        public static function named(string $name): self
        {
        }

        /**
         * The format `bytes` are in, by how they start, or null where it is none this component reads.
         * Only the start is looked at and no entry is parsed, so the answer is a promise of nothing:
         * the reader still decides whether the file can be read.
         */
        public static function detect(#[SensitiveParameter] string $bytes): ?self
        {
        }
    }

    /** What a reader is told besides the file: the year it is read in, and the limits it is held to. */
    final class Options
    {
        /** The earliest year a reader reads in. */
        public const int EARLIEST_YEAR = -32_768;

        /** The latest year a reader reads in. */
        public const int LATEST_YEAR = 32_767;

        /** The year the file is read in, which settles a two-digit year. */
        public readonly int $year;

        /**
         * Every limit, by name: those given, and the reader's own for the rest.
         *
         * @var array{
         *     bytes: int, line: int, lines: int, field: int, cells: int, file_cells: int, entries: int, depth: int
         * }
         */
        public readonly array $limits;

        /**
         * @param array<array-key, mixed> $limits each a whole number, by name: `bytes`, `line`, `lines`,
         *                                        `field`, `cells`, `file_cells`, `entries` or `depth`
         *
         * @throws ValueError for a year outside what a reader reads, a limit that is not a whole number
         *                    of zero or more, or one there is not
         */
        public function __construct(int $year, #[SensitiveParameter] ?array $limits = null)
        {
        }
    }

    /** Reads a bank's export. */
    final class Reader
    {
        /**
         * Every statement of `bytes`, read as `format`, or as the format they are detected to be where
         * it is null.
         *
         * @return list<Statement>
         *
         * @throws Unreadable
         */
        public static function read(
            #[SensitiveParameter]
            string $bytes,
            Options $options,
            ?Format $format = null,
        ): array {
        }
    }

    /**
     * One statement of a file, as the model writes it in every language: the account, the period,
     * the balances, every entry and what the reader remarked.
     */
    final class Statement
    {
        /**
         * The statement with every key present, `null` where the file states nothing.
         *
         * @return array<string, mixed>
         */
        public function toArray(): array
        {
        }

        /** The statement as JSON, as every language writes it, which tells an empty object from an empty list. */
        public function toJson(): string
        {
        }

        /**
         * Whether the opening balance plus every entry is the closing balance: `'balanced'`,
         * `['unchecked' => <why>]` where there is nothing to check against, or `['unbalanced' =>
         * ['difference' => ['minor' => …, 'currency' => …]]]` where they do not add up.
         *
         * @return 'balanced'|array{unchecked: string}|array{
         *     unbalanced: array{difference: array{minor: int, currency: string}},
         * }
         */
        public function check(): string|array
        {
        }
    }

    /** A file that cannot be read. It says where, and never what. Only the extension makes one. */
    final class Unreadable extends UnexpectedValueException implements Explain, Refusal
    {
        /** The name of the refusal in every language, such as `malformed`. */
        public readonly string $reason;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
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
