<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use Lunarlight\Codeowners\Internal\Quoted;
use SensitiveParameter;
use Stringable;

/**
 * Why a line is skipped, and what the reason holds: a number, the word that is no owner, or a
 * regular expression's complaint.
 *
 * A reason quotes at most an owner the line writes or a regular expression's complaint, never
 * the pattern, so a line's reason can be shown beside its number.
 */
final readonly class Reason implements Stringable
{
    /** @internal */
    public function __construct(
        private Skip $skip,
        private ?int $number = null,
        #[SensitiveParameter]
        private ?string $said = null,
    ) {}

    /** Why the line is skipped. */
    public function skip(): Skip
    {
        return $this->skip;
    }

    /**
     * The number the reason holds: how long the line is, in bytes; how many owners it names; the
     * line that replaces it; or the most bytes its expression may compile to. Null where it holds
     * none.
     */
    public function number(): ?int
    {
        return $this->number;
    }

    /** The word that is no owner, or what is wrong with the expression; null where it holds neither. */
    public function said(): ?string
    {
        return $this->said;
    }

    /** The reason's kind, in `snake_case`: what a caller matches on and what a vector expects. */
    public function kind(): string
    {
        return $this->skip->value;
    }

    public function __toString(): string
    {
        $quoted = Quoted::escaped($this->said ?? '');

        return match ($this->skip) {
            Skip::TooLong => "it is {$this->number} bytes long, more than is read",
            Skip::TooManyOwners => "it names {$this->number} owners, more than are read",
            Skip::Negated => 'GitHub does not read a pattern starting with `!`',
            Skip::EscapedComment => 'GitHub does not read a pattern starting with `\#`',
            Skip::Bracket => 'GitHub does not read `[ ]` in a pattern',
            Skip::Escape => 'GitHub does not read `\` in a pattern',
            Skip::NoPath => 'the pattern names no path, or holds `//`',
            Skip::NotAnOwner => "`{$quoted}` is no owner GitHub reads: write @login, @org/team or an email address",
            Skip::NoOwner => 'it names no owner Forgejo reads',
            Skip::UnclosedHeading => 'its section heading never closes with `]`',
            Skip::Replaced => "line {$this->number} writes the same pattern in the same section, "
                . 'and GitLab keeps only the last',
            Skip::Regex => "its pattern is no regular expression that is read: {$quoted}",
            Skip::Compiled => "its pattern compiles to more than {$this->number} bytes",
            Skip::PatternTooLong => 'its pattern is longer than a glob holds',
            Skip::EndsReading => 'it is 64 KiB or longer, and Forgejo reads neither it nor any line after it',
        };
    }
}
