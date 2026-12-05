<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

/**
 * One thing a doctor checks, and how to check it.
 *
 * No check ships with this package. What is worth checking is a project's own business: its
 * config, its store, its credentials. `run` answers a {@see Finding} and never throws: a check
 * that could not look, because the service was down or the file unreadable, has found
 * something, and says so as a finding that fails or was skipped.
 */
interface Check
{
    /**
     * What names the check in every report, the same between runs and releases:
     * `cache.reachable`. A program tells findings apart by it, so it is not translated.
     */
    public function id(): string;

    /** What is checked, in a few words a person reads: `The cache`. */
    public function title(): string;

    /** Looks, and says what was found. */
    public function run(): Finding;
}
