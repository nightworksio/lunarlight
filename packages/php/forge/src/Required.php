<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a branch requires before a pull request into it is merged. */
final readonly class Required
{
    /**
     * @param list<string> $checks
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        private array $checks = [],
        private bool $pipeline = false,
    ) {}

    /**
     * The names of the checks that must pass, each once, in the order the forge first names them:
     * on GitHub those its branch protection and its rulesets require, together; on Forgejo those its
     * branch protection names, which may be patterns a name is matched against. GitLab requires no
     * check by its name.
     *
     * @return list<string>
     */
    public function checks(): array
    {
        return $this->checks;
    }

    /**
     * Whether every pipeline must succeed, as a GitLab project may require of each merge request; no
     * other forge has such a rule.
     */
    public function pipeline(): bool
    {
        return $this->pipeline;
    }
}
