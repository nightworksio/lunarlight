<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use SensitiveParameter;

/** One event a workflow runs on, with the filters it is narrowed by. */
final readonly class Trigger
{
    /**
     * @internal
     *
     * @param list<array{string, list<string>}> $filters
     */
    public function __construct(
        /** The event, such as `push` or `pull_request_target`. */
        #[SensitiveParameter]
        public string $event,
        /**
         * Each filter, in the order written: its key, such as `branches` or `types`, and its values;
         * a schedule's under `cron`. A key whose value is a mapping, such as `inputs`, is no filter.
         */
        #[SensitiveParameter]
        public array $filters = [],
    ) {}

    /**
     * The values of the filter `name`, where it is written.
     *
     * @return ?list<string>
     */
    public function filter(string $name): ?array
    {
        foreach ($this->filters as [$key, $values]) {
            if ($key === $name) {
                return $values;
            }
        }

        return null;
    }
}
