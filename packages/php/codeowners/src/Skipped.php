<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use Stringable;

/**
 * A line of the file that gives no owner, and why.
 *
 * A skipped line matches no path, so on GitHub and GitLab the matching line before it decides
 * instead, which is what the forge does with a line it skips.
 */
final readonly class Skipped implements Stringable
{
    /** @internal */
    public function __construct(
        private int $line,
        private Reason $reason,
    ) {}

    /** The line's number, from 1. */
    public function line(): int
    {
        return $this->line;
    }

    /** Why it is skipped. */
    public function reason(): Reason
    {
        return $this->reason;
    }

    public function __toString(): string
    {
        return "line {$this->line} is skipped: {$this->reason}";
    }
}
