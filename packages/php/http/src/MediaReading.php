<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/**
 * How a media type from elsewhere is read, as the Rust crate's `MediaReading` says it.
 *
 * Strictly by default, as RFC 9110 writes one, so that every reader takes a field the same way.
 * Some servers write a parameter no grammar reads, an unquoted `profile=https://…` or a `charset`
 * with no value, and a caller that has to take their answers may read leniently instead.
 */
enum MediaReading: string
{
    /** As RFC 9110 writes a media type, and nothing else. */
    case Strict = 'strict';

    /**
     * As RFC 9110 writes one, and a parameter it does not: one with no `=` is read past, one with
     * space around its `=` is read, and an unquoted value runs to the next `;`, its space at the end
     * left out, in any printable ASCII but `"`. The type and the subtype are still tokens, a quoted
     * string is still whole, and the bounds are the same.
     */
    case Lenient = 'lenient';
}
