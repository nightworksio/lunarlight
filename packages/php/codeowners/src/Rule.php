<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use SensitiveParameter;

/** A line the file's forge reads: its pattern and its owners. */
final readonly class Rule
{
    /**
     * @internal
     *
     * @param list<Owner> $owners
     */
    public function __construct(
        private int $line,
        #[SensitiveParameter]
        private string $pattern,
        private bool $negated,
        #[SensitiveParameter]
        private array $owners,
        private ?int $section = null,
        private bool $optional = false,
        private int $approvals = 0,
    ) {}

    /** The line's number, from 1. */
    public function line(): int
    {
        return $this->line;
    }

    /** The pattern as the line writes it, without the `!` that negates it. */
    public function pattern(): string
    {
        return $this->pattern;
    }

    /**
     * Whether a `!` opens the pattern: on GitLab an exemption, which takes a path it matches out
     * of its section; on Forgejo a rule that applies to each path its expression does not match.
     */
    public function negated(): bool
    {
        return $this->negated;
    }

    /**
     * The owners it names, in the order the forge reads them: on GitLab a line naming none takes
     * its heading's. It may name none, and then the paths it decides have no owner.
     *
     * @return list<Owner>
     */
    public function owners(): array
    {
        return $this->owners;
    }

    /** GitLab: the section it is in, as an index into {@see Codeowners::sections()}. Null on GitHub and Forgejo. */
    public function section(): ?int
    {
        return $this->section;
    }

    /** GitLab: whether its heading is optional, `^[Name]`, so that its owners' approval is not required. */
    public function optional(): bool
    {
        return $this->optional;
    }

    /** GitLab: how many approvals its heading asks for, `[Name][2]`, and 0 where it asks for no number. */
    public function approvals(): int
    {
        return $this->approvals;
    }
}
