<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** Where a check stands, as every forge's states are read into one. */
enum CheckState: string
{
    /** Not done yet: queued, running, or waiting for a person. */
    case Pending = 'pending';
    /** Done, and it does not stand in the way: passed, skipped or neutral. */
    case Passed = 'passed';
    /** Done, and it failed, errored, was cancelled or timed out. */
    case Failed = 'failed';
}
