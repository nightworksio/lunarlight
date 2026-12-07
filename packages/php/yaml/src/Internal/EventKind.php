<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * What the parser says a text holds, one event at a time.
 *
 * @internal
 */
enum EventKind
{
    case StreamStart;
    case StreamEnd;
    case DocumentStart;
    case DocumentEnd;
    /** With the number of the anchor it names. */
    case Alias;
    /** With its text, its style, its anchor and whether it is tagged. */
    case Scalar;
    /** With its anchor and whether it is tagged. */
    case SequenceStart;
    case SequenceEnd;
    /** With its anchor and whether it is tagged. */
    case MappingStart;
    case MappingEnd;
}
