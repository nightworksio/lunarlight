<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Csv\Row;
use Lunarlight\Statement\Unreadable;
use SensitiveParameter;

/**
 * Telling which format a file is in, and reading it as that.
 *
 * A person uploads "the export from my bank" and does not know what it is called. `detect` looks
 * at the start of the file and nothing more: it parses no entry, so it is cheap enough to run on
 * anything, and a file it names may still be refused by the reader.
 *
 * @internal
 */
final class Formats
{
    /** How much of a file `detect` looks at. Every format names itself well before this. */
    private const int HEAD = 8192;

    /** Which CAMT message an XML document declares by its namespace, and which by its message element. */
    private const array CAMT = [
        'camt052' => ['xsd:camt.052.', 'BkToCstmrAcctRpt'],
        'camt053' => ['xsd:camt.053.', 'BkToCstmrStmt'],
        'camt054' => ['xsd:camt.054.', 'BkToCstmrDbtCdtNtfctn'],
    ];

    /**
     * The text of the head of `bytes`, or nothing where it is no text. A cut through UTF-16 may part
     * a surrogate pair, whose first half is then alone at the end: the head without that unit is
     * read instead.
     */
    private static function head(#[SensitiveParameter] string $bytes, bool $cut): ?string
    {
        foreach ($cut ? [self::HEAD, self::HEAD - 2] : [self::HEAD] as $length) {
            try {
                return Text::decode(substr($bytes, 0, $length));
            } catch (Unreadable) {
                continue;
            }
        }

        return null;
    }

    /** The format `bytes` are in, by how they start, or nothing when it is none this package reads. */
    public static function detect(#[SensitiveParameter] string $bytes): ?string
    {
        $cut = \strlen($bytes) > self::HEAD;
        $decoded = self::head($bytes, $cut);
        if ($decoded === null) {
            return null;
        }
        // What was cut off mid-line is not a line to judge by.
        $end = strrpos($decoded, "\n");
        $head = Text::trimStart($cut && $end !== false ? substr($decoded, 0, $end) : $decoded);
        if (str_starts_with($head, '<')) {
            return self::camt($head);
        }
        $lines = Text::lines($head);
        if (Lists::any($lines, static fn(
            #[SensitiveParameter]
            string $line,
        ): bool => str_starts_with(Text::trimStart($line), ':20:'))) {
            return 'mt940';
        }
        if (Coda::heads($lines[0] ?? '')) {
            return 'coda';
        }
        try {
            $rows = Rows::all($head, ',', new Limits());
        } catch (Unreadable) {
            return null;
        }
        $first = array_find($rows, static fn(Row $row): bool => !$row->isBlank());

        return $first === null ? null : self::csv($first);
    }

    /**
     * Every statement of `bytes`, read as `format`. The three CAMT messages are read by one
     * reader, which takes whichever of them the document is.
     *
     * @return list<Open>
     *
     * @throws Unreadable
     */
    public static function read(
        #[SensitiveParameter]
        string $format,
        #[SensitiveParameter]
        string $bytes,
        Limits $limits,
        int $year,
    ): array {
        return match ($format) {
            'camt052', 'camt053', 'camt054' => Camt::read($bytes, $limits),
            'mt940' => Mt940::read($bytes, $limits, $year),
            'coda' => Coda::read($bytes, $limits, $year),
            'paypal-csv' => PayPal::read($bytes, $limits),
            'asn-csv' => Positional::asn()->read($bytes, $limits),
            'ing-nl-csv' => Named::ingNl()->read($bytes, $limits),
            'n26-csv' => Named::n26()->read($bytes, $limits),
            default => Named::revolut()->read($bytes, $limits),
        };
    }

    /**
     * Which CAMT message an XML document is: by the namespace it declares, or by its message
     * element where a bank left the namespace out.
     */
    private static function camt(#[SensitiveParameter] string $head): ?string
    {
        foreach ([0, 1] as $mark) {
            foreach (self::CAMT as $format => $marks) {
                if (str_contains($head, $marks[$mark])) {
                    return $format;
                }
            }
        }

        return null;
    }

    /** Which CSV export a first row belongs to. */
    private static function csv(Row $first): ?string
    {
        return match (true) {
            PayPal::speaks($first) => 'paypal-csv',
            Named::ingNl()->recognises($first) => 'ing-nl-csv',
            Named::n26()->recognises($first) => 'n26-csv',
            Named::revolut()->recognises($first) => 'revolut-csv',
            Positional::asn()->recognises($first) => 'asn-csv',
            default => null,
        };
    }
}
