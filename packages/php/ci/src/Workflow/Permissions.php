<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use SensitiveParameter;

/**
 * What a workflow or a job may do with its `GITHUB_TOKEN`: every scope at once, `read-all` or
 * `write-all`, or each scope named with its access, every other scope none, as the Rust crate's
 * `Permissions` holds it.
 */
final readonly class Permissions
{
    /**
     * @internal
     *
     * @param list<array{string, Access}> $scopes
     */
    public function __construct(
        /** `read-all` or `write-all`, or null where each scope is named. */
        #[SensitiveParameter]
        public ?string $all,
        /** Each scope named, with its access, in the order written; `{}` names none. */
        #[SensitiveParameter]
        public array $scopes = [],
    ) {}

    /** The access to `scope`, such as `contents` or `id-token`. */
    public function access(#[SensitiveParameter] string $scope): Access
    {
        if ($this->all !== null) {
            return $this->all === 'read-all' ? Access::Read : Access::Write;
        }
        foreach ($this->scopes as [$named, $access]) {
            if ($named === $scope) {
                return $access;
            }
        }

        return Access::None;
    }
}
