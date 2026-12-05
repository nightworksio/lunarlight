<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

/**
 * How far a request got that nothing answered, as the format spells it: no connection was
 * allowed, none was made, it broke, or the answer took too long.
 */
enum Failure: string
{
    case Refused = 'refused';
    case Unconnected = 'unconnected';
    case Broken = 'broken';
    case TimedOut = 'timed_out';
}
