<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * What a token is.
 *
 * @internal
 */
enum TokenKind
{
    case StreamStart;
    case StreamEnd;
    case VersionDirective;
    /** With its handle as the text and its prefix as the suffix. */
    case TagDirective;
    case ReservedDirective;
    case DocumentStart;
    case DocumentEnd;
    case ByteOrderMark;
    case BlockSequenceStart;
    case BlockMappingStart;
    case BlockEnd;
    case FlowSequenceStart;
    case FlowSequenceEnd;
    case FlowMappingStart;
    case FlowMappingEnd;
    case BlockEntry;
    case FlowEntry;
    case Key;
    case Value;
    /** With the name it names as the text. */
    case Alias;
    /** With its name as the text. */
    case Anchor;
    /** With its handle as the text, and its suffix. */
    case Tag;
    /** With its text and its style. */
    case Scalar;
}
