<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use SensitiveParameter;

/** The rules that decide a path's owners. */
final readonly class Ownership
{
    /**
     * @internal
     *
     * @param list<Rule> $rules
     */
    public function __construct(#[SensitiveParameter] private array $rules) {}

    /**
     * The rules that decide the path's owners, in the file's order: on GitHub the last that
     * matches, on GitLab the last that matches in each section no exemption takes it out of, and
     * on Forgejo every one that applies.
     *
     * @return list<Rule>
     */
    public function rules(): array
    {
        return $this->rules;
    }

    /**
     * Every owner those rules name, each once, in the order they name them.
     *
     * @return list<Owner>
     */
    public function owners(): array
    {
        $owners = [];
        foreach ($this->rules as $rule) {
            foreach ($rule->owners() as $owner) {
                if (!array_any($owners, $owner->equals(...))) {
                    $owners[] = $owner;
                }
            }
        }

        return $owners;
    }
}
