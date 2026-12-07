<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Section;
use Lunarlight\Codeowners\Skipped;
use Lunarlight\Glob\Glob;

/**
 * What reading one forge's file gives, before it is a {@see \Lunarlight\Codeowners\Codeowners}.
 *
 * @internal
 */
final class Parts
{
    /** @var list<Rule> */
    public array $rules = [];

    /**
     * How each rule's pattern is matched, by the rule's index: a path any of the globs matches,
     * a path the program matches, or, where it is null, no path.
     *
     * @var list<list<Glob>|Program|null>
     */
    public array $matchers = [];

    /** @var list<Section> */
    public array $sections = [];

    /** @var list<list<int>> GitLab: each section's rules, as indices into the rules, in the order GitLab asks them */
    public array $sectioned = [];

    /** @var list<Skipped> */
    public array $skipped = [];
}
