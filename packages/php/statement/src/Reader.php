<?php

declare(strict_types=1);

namespace Lunarlight\Statement;

use Lunarlight\Bytes\Lists;
use Lunarlight\Statement\Internal\Formats;
use Lunarlight\Statement\Internal\Limits;
use Lunarlight\Statement\Internal\Open;
use Lunarlight\Statement\Internal\Refused;
use SensitiveParameter;

/**
 * Reads the statement files a bank exports: CAMT.052, .053 and .054, MT940, CODA, the activity
 * export of PayPal and the CSV exports of ASN Bank, ING, N26 and Revolut.
 *
 * A file is held to the limits of its {@see Options} before it is read, and an XML document
 * that declares a document type, names an entity or nests deeper than its limit is refused, so
 * a file that was uploaded can be read as it is.
 */
final class Reader
{
    /**
     * Every statement of `bytes`, in the order of the file, read as `format`, or as the format
     * they are detected to be where it is null.
     *
     * @return list<Statement>
     *
     * @throws Unreadable where the file cannot be read as the format, or no format is detected
     */
    public static function read(#[SensitiveParameter] string $bytes, Options $options, ?Format $format = null): array
    {
        $named = ($format === null ? Formats::detect($bytes) : $format->value) ?? throw Refused::notThisFormat();
        $limits = new Limits(...$options->limits);

        return Lists::map(
            static fn(Open $statement): Statement => new Statement($statement),
            Formats::read($named, $bytes, $limits, $options->year),
        );
    }
}
