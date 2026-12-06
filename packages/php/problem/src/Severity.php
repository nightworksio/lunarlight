<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

/**
 * How much a problem matters.
 *
 * Four levels, deliberately. More would not be applied consistently, and severity applied
 * inconsistently is worse than severity that is coarse. A code is declared with one, and a
 * problem reads it from there, so what a problem says about itself and what is published about
 * its code cannot differ.
 *
 * Each is its name in lower case: the same in every language and in every document.
 */
enum Severity: string
{
    /** For the record: nothing has to be done. */
    case Advisory = 'advisory';

    /** Degraded or risky, and still working. */
    case Warning = 'warning';

    /** Something is broken. What a code is unless it says otherwise. */
    case Error = 'error';

    /** The consequences reach outside the machine, or data is at risk. */
    case Critical = 'critical';
}
