<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

/**
 * How a key and its separator are written, which says what is under it.
 *
 * @internal
 */
enum Written
{
    /** `"key":` or `[key] =>`: whatever follows is its value. */
    case Quoted;

    /** `key=`, with no space. */
    case Joined;

    /** `key:`, which may be within a sentence. */
    case Colon;

    /** `key:`, where no sentence is written so. */
    case Sure;

    /** `key = `. */
    case Assigned;
}
