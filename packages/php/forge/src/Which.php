<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** Which issues or pull requests a listing asks for. */
enum Which
{
    /** The open ones. */
    case Open;
    /** Every one, open or not. */
    case All;

    /** What `state` in the query is, on `forge`. */
    public function state(Forge $forge): string
    {
        return match ($this) {
            self::Open => $forge === Forge::GitLab ? 'opened' : 'open',
            self::All => 'all',
        };
    }
}
