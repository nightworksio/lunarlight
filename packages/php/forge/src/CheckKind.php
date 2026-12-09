<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** Which of a forge's two kinds of check one is. */
enum CheckKind: string
{
    /** A GitHub check run, which an app reports. */
    case Run = 'run';
    /**
     * A commit status, by its context on GitHub and Forgejo, or a GitLab pipeline's job or an
     * external status by its name.
     */
    case Status = 'status';
}
