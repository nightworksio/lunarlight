<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** What a kept comment is on: an issue, or a pull request, GitLab's merge request, by its number. */
final readonly class On
{
    private function __construct(public bool $pull, public int $number) {}

    /** The issue `number`. */
    public static function issue(int $number): self
    {
        return new self(false, $number);
    }

    /** The pull request `number`, GitLab's merge request. */
    public static function pull(int $number): self
    {
        return new self(true, $number);
    }
}
