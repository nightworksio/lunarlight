<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * How a scalar is written: plainly, in quotes of either kind, or as a block, literal or folded.
 *
 * Only a plain scalar is read by the schema, and the rest are text, so the kind of quotes or of
 * block is not kept.
 *
 * @internal
 */
enum Style
{
    case Plain;
    case Quoted;
    case Block;
}
