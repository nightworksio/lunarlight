<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Workflow;

/** Why a `uses:` names nothing a runner runs, by its name in every language. */
enum UsesKind: string
{
    /** It is empty. */
    case Empty = 'empty';
    /** It holds an expression, which a runner does not evaluate there. */
    case Expression = 'expression';
    /** A repository's action names no ref. */
    case NoReference = 'no_reference';
    /**
     * It holds white space or a control character, a part of its name is empty, it has more than one
     * `@`, or it is in none of the forms.
     */
    case Malformed = 'malformed';

    /** What it means, as the Rust crate's `UsesError` says it. */
    public function says(): string
    {
        return match ($this) {
            self::Empty => 'uses names nothing',
            self::Expression => 'uses holds an expression, which a runner does not evaluate there',
            self::NoReference => 'uses names an action with no ref after an @',
            self::Malformed => 'uses is not owner/repository[/path]@ref, ./path or docker://image',
        };
    }
}
