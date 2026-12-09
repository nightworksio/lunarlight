<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

/**
 * How a text value is written, so that a program that shows it, or writes a new one in its place,
 * can say so. Each case is the word the vectors write for it.
 */
enum Style: string
{
    /** Without quotes. */
    case Plain = 'plain';

    /** Between `'`. */
    case Single = 'single';

    /** Between `"`. */
    case Double = 'double';

    /** A block that keeps its line ends, after `|`. */
    case Literal = 'literal';

    /** A block that folds its lines, after `>`. */
    case Folded = 'folded';
}
