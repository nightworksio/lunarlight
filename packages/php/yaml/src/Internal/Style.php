<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * How a scalar is written.
 *
 * @internal
 */
enum Style
{
    case Plain;
    case Single;
    case Double;
    case Literal;
    case Folded;
}
