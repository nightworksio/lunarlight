<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * Where the parser is in the grammar. The end of a mapping without braces in a flow sequence is
 * a state too, and is the place it ends at, a {@see Marker}.
 *
 * @internal
 */
enum State
{
    case StreamStart;
    case DocumentStart;
    case DocumentContent;
    case DocumentEnd;
    case BlockNode;
    case BlockSequenceFirstEntry;
    case BlockSequenceEntry;
    case IndentlessSequenceEntry;
    case BlockMappingFirstKey;
    case BlockMappingKey;
    case BlockMappingValue;
    case FlowSequenceFirstEntry;
    case FlowSequenceEntry;
    case FlowSequenceEntryMappingKey;
    case FlowSequenceEntryMappingValue;
    case FlowMappingFirstKey;
    case FlowMappingKey;
    case FlowMappingValue;
    case FlowMappingEmptyValue;
}
