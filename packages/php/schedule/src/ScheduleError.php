<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use RuntimeException;

/**
 * Why a text is not a schedule or a quiet window. It holds the reason and the field it is about,
 * and nothing of the text, so it may be printed.
 */
final class ScheduleError extends RuntimeException
{
    /** Its reason's name, the word a vector expects, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(public readonly Reason $reason, public readonly ?Field $field = null)
    {
        $this->kind = $reason->value;
        parent::__construct($reason->says($field));
    }
}
