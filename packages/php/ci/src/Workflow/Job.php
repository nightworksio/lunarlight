<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use SensitiveParameter;

/** A job of a workflow. An expression in any of it is kept as text. */
final readonly class Job
{
    /**
     * @internal
     *
     * @param list<string> $needs
     * @param list<Step> $steps
     */
    public function __construct(
        /** Its id, the key it is written under. */
        #[SensitiveParameter]
        public string $id,
        /** The line its id is on, from one. */
        public int $line,
        public ?string $name,
        /** Its `if`. */
        #[SensitiveParameter]
        public ?string $condition,
        /** The ids of the jobs its `needs` names. */
        #[SensitiveParameter]
        public array $needs,
        /** Its own permissions, which take the place of the workflow's. */
        public ?Permissions $permissions,
        /** The reusable workflow it calls, where it calls one. */
        public ?Used $uses,
        /** Its steps, in order. */
        #[SensitiveParameter]
        public array $steps,
    ) {}
}
