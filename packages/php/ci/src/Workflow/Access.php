<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

/** The access to one scope of a `GITHUB_TOKEN`, as a workflow writes it. */
enum Access: string
{
    case Read = 'read';
    /** Write, which reads too. */
    case Write = 'write';
    case None = 'none';
}
