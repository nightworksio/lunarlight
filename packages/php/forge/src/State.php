<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** Where an issue or a pull request stands, by its name in lower case. */
enum State: string
{
    /**
     * Open: GitHub's and Forgejo's `open`, GitLab's `opened`, and a GitLab merge request's
     * `locked`, which it is for the moment it is merged.
     */
    case Open = 'open';
    /** Closed, and for a pull request not merged. */
    case Closed = 'closed';
    /** A pull request merged. */
    case Merged = 'merged';

    /** Its name, in lower case: `open`, `closed` or `merged`. */
    public function name(): string
    {
        return $this->value;
    }
}
