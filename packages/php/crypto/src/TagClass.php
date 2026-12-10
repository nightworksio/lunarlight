<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/** The class of a DER tag: whose numbering its number is in, by its name in every language. */
enum TagClass: string
{
    /** ASN.1's own types: `INTEGER`, `SEQUENCE` and the rest. */
    case Universal = 'universal';

    /** A type an application defines. */
    case Application = 'application';

    /** A field of the structure it is in, by its number there: `[0]`. */
    case Context = 'context';

    /** A type an organisation defines. */
    case Private = 'private';
}
