<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use RuntimeException;

/** Why a `uses:` names nothing a runner runs. It holds its kind alone, and nothing of the text. */
final class UsesError extends RuntimeException implements Explain
{
    /** Why, in `snake_case`: the name of its {@see UsesKind}, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(public readonly UsesKind $reason)
    {
        $this->kind = $reason->value;
        parent::__construct($reason->says());
    }

    public function explain(Code $code): Problem
    {
        return new Problem(
            $code,
            'A uses: names nothing a runner runs.',
            'The runner refuses the workflow before any of its jobs starts.',
            'Write it as owner/repository[/path]@ref, ./path or docker://image, with no expression.',
        )->withDetail($this->getMessage());
    }
}
