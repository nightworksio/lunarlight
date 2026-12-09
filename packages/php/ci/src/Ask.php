<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

use SensitiveParameter;

/**
 * What the caller asks of the run's ID token, as the Rust crate's `Ask` holds it: the audience it
 * is meant for, and where a CI leaves the choice to the job, the variable it is in or the service
 * connection it is for. Each is null where it is not asked.
 */
final readonly class Ask
{
    public function __construct(
        /**
         * The audience the token is meant for, such as the provider a cloud's federation names.
         * GitHub Actions is asked for it; every other CI's audience is set where the token is made,
         * so a token it holds is checked to name it.
         */
        public ?string $audience = null,
        /**
         * The variable that holds the token, on any CI: GitLab CI's, which a job's `id_tokens`
         * names, or one a job sets by its own means. Nothing is asked where it is given.
         */
        #[SensitiveParameter]
        public ?string $variable = null,
        /** The service connection Azure Pipelines makes the token for, in place of the one its task names. */
        #[SensitiveParameter]
        public ?string $serviceConnection = null,
    ) {}
}
