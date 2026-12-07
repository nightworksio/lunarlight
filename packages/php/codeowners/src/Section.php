<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

/** A GitLab section: the entries under one or more headings of its name. */
final readonly class Section
{
    /** @internal */
    public function __construct(private string $name, private bool $optional) {}

    /** Its name, as its first heading writes it: `codeowners` for the entries before any heading. */
    public function name(): string
    {
        return $this->name;
    }

    /**
     * Whether it is optional: it has entries, and every one of them is under an optional heading.
     * One heading of its name that is not optional makes the section required, as GitLab reads it.
     */
    public function optional(): bool
    {
        return $this->optional;
    }
}
