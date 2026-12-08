<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use RuntimeException;

/**
 * Why a whole file is refused, or why a path's owners are not looked for.
 *
 * A line that cannot be read is no error: it is {@see Skipped}, and the rest of the file is
 * read, as each forge reads it. Each of these holds numbers at most, and nothing of the file or
 * the path, so any of them may be printed.
 */
final class CodeownersError extends RuntimeException implements Explain
{
    /** What it means that a file passes a limit: it is refused whole. */
    private const string LARGER = 'The file is larger in one place than this application reads.';

    /** What it means that a path is refused: the file was read, and no rule was matched against the path. */
    private const string UNASKED = 'No owners were looked for, so none were named.';

    /** @internal */
    public function __construct(
        /** What is wrong. */
        public readonly Kind $reason,
        /** The most bytes, lines or compiled bytes that are read. */
        public readonly int $most,
        /**
         * How long the file or the path is, in bytes, or how many lines the file has; null where it
         * is too large compiled.
         */
        public readonly ?int $found = null,
    ) {
        parent::__construct($this->sentence());
    }

    /** What is wrong, in `snake_case`: the name of the {@see CodeownersError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What is wrong. */
    public function reason(): Kind
    {
        return $this->reason;
    }

    public function explain(Code $code): Problem
    {
        [$what, $means, $todo] = match ($this->reason) {
            Kind::TooLong, Kind::TooManyLines => [
                'The CODEOWNERS file cannot be read.',
                self::LARGER,
                'Check that it is the file you meant, and split it if it is.',
            ],
            Kind::Compiled => [
                "The CODEOWNERS file's patterns cannot be read together.",
                self::LARGER,
                'Write fewer or simpler patterns, or raise the limit if the file is the one you meant.',
            ],
            Kind::PathTooLong => [
                'The path is longer than its owners are looked for.',
                self::UNASKED,
                'Check that the path is one in the repository, or raise the limit if it is.',
            ],
        };

        return new Problem($code, $what, $means, $todo)->withDetail($this->getMessage());
    }

    private function sentence(): string
    {
        return match ($this->reason) {
            Kind::TooLong => "the file is {$this->found} bytes long, and at most {$this->most} are read",
            Kind::TooManyLines => "the file has {$this->found} lines, and at most {$this->most} are read",
            Kind::Compiled => "the file's expressions compile to more than {$this->most} bytes together",
            Kind::PathTooLong => "the path is {$this->found} bytes long, and at most {$this->most} are read",
        };
    }
}
