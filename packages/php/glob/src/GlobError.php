<?php

declare(strict_types=1);

namespace Lunarlight\Glob;

use RuntimeException;

/**
 * Why a glob is refused, or why a path does not stay below its root.
 *
 * Each holds a number at most and nothing of the text, so any of them may be printed.
 */
final class GlobError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** What is wrong. */
        public readonly Reason $reason,
        /** How long the glob is, in bytes, where it is too long. */
        public readonly ?int $length = null,
    ) {
        parent::__construct($this->sentence());
    }

    /** What is wrong, in `snake_case`: the name of the {@see GlobError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What is wrong. */
    public function reason(): Reason
    {
        return $this->reason;
    }

    private function sentence(): string
    {
        return match ($this->reason) {
            Reason::TooLong => "the glob is {$this->length} bytes long, and at most " . Glob::MOST_BYTES . ' are read',
            Reason::Absolute => 'it starts at the root of a file system, not below it',
            Reason::Parent => 'a segment of it is `..`, which climbs out of its root',
            Reason::Backslash => 'it holds a `\`, which one file system reads as a separator and another does not',
        };
    }
}
