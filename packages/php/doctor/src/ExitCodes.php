<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

/**
 * The exit code a doctor ends its process with, for a report that warns and for one that
 * fails. Doctors do not agree on this, so it is the caller's to say. A report that holds, or
 * whose every check was skipped, is 0 for all of them.
 */
final readonly class ExitCodes
{
    public function __construct(
        /** The code of a report with a warning and no failure. */
        public int $warn,
        /** The code of a report with a failure. */
        public int $fail,
    ) {}

    /** 1 on a failure and 0 otherwise: a warning is read, and does not stop a pipeline. */
    public static function failures(): self
    {
        return new self(0, 1);
    }

    /** 1 on a warning and 2 on a failure: a pipeline tells the two apart, and stops on either. */
    public static function graded(): self
    {
        return new self(1, 2);
    }
}
