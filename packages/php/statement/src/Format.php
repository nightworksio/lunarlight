<?php

declare(strict_types=1);

namespace Lunarlight\Statement;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Text;
use Lunarlight\Native\Statement\Format as NativeFormat;
use Lunarlight\Statement\Internal\Formats;
use SensitiveParameter;
use ValueError;

/** A format this package reads, by the name it has in every language. */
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
     * The format `name` names, for a caller that is handed a format by its name. Unlike
     * `from()`, it refuses a name there is not in the words every language refuses it in.
     *
     * @throws ValueError for a format there is not
     */
    public static function named(string $name): self
    {
        if (Extension::answers('statement')) {
            return self::from(NativeFormat::named($name));
        }

        return self::tryFrom($name) ?? throw new ValueError('there is no format ' . Text::debugQuoted($name));
    }

    /**
     * The format `bytes` are in, by how they start, or nothing when it is none this package reads.
     * Only the first eight kilobytes are looked at and no entry is parsed, so the answer is a
     * promise of nothing: the reader still decides whether the file can be read.
     */
    public static function detect(#[SensitiveParameter] string $bytes): ?self
    {
        $name = Extension::answers('statement') ? NativeFormat::detect($bytes) : Formats::detect($bytes);

        return $name === null ? null : self::from($name);
    }
}
