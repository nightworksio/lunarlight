<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

/** Which way a text is read, by the name HTML's `dir` and MessageFormat 2's `u:dir` give it. */
enum Direction: string
{
    /** From left to right. */
    case Ltr = 'ltr';

    /** From right to left. */
    case Rtl = 'rtl';
}
