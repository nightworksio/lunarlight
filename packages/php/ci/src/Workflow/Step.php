<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use SensitiveParameter;

/** A step of a job. An expression in any of it is kept as text. */
final readonly class Step
{
    /** @internal */
    public function __construct(
        /** The line it starts on, from one. */
        public int $line,
        #[SensitiveParameter]
        public ?string $id,
        public ?string $name,
        /** Its `if`. */
        #[SensitiveParameter]
        public ?string $condition,
        /** The action it runs, where it runs one. */
        public ?Used $uses,
        /** The commands it runs, where it runs some. */
        #[SensitiveParameter]
        public ?string $run,
    ) {}
}
