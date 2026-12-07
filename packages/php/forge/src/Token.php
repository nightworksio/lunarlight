<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Secret\Secret;

/**
 * The token a request carries, held as a {@see Secret}, so a dump of it, of an {@see Api} or of a
 * request shows none.
 */
final readonly class Token
{
    private function __construct(
        /** Whether it is a CI job's own token, which GitLab takes in a header of its own. */
        public bool $job,
        public Secret $secret,
    ) {}

    /**
     * A personal, project, OAuth or app installation access token: sent as a bearer token to
     * GitHub and GitLab, and as `token` to Forgejo, as each documents.
     */
    public static function access(Secret $secret): self
    {
        return new self(false, $secret);
    }

    /**
     * A CI job's own token, such as `GITHUB_TOKEN` or GitLab's `CI_JOB_TOKEN`: sent as GitLab's
     * `JOB-TOKEN` header there, which is how GitLab takes one, and as an access token elsewhere.
     * A job token reaches only what the forge lets jobs reach.
     */
    public static function job(Secret $secret): self
    {
        return new self(true, $secret);
    }
}
