<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use SensitiveParameter;

/** A `uses:` of a workflow: its text, the line it is on, and what it names, or why it names nothing a runner runs. */
final readonly class Used
{
    /** @internal */
    public function __construct(
        /** The text, as written. */
        #[SensitiveParameter]
        public string $text,
        /** The line it is on, from one. */
        public int $line,
        /** What it names, or why it names nothing a runner runs. */
        public Uses|UsesError $uses,
    ) {}

    /** Whether what it names cannot change, as {@see Uses::pinned()} says; not where it names nothing. */
    public function pinned(): bool
    {
        return $this->uses instanceof Uses && $this->uses->pinned();
    }
}
