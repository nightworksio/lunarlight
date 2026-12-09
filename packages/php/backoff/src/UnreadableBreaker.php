<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use UnexpectedValueException;

/**
 * A kept breaker that is not one: not an object of its five keys, or a number out of the range a
 * breaker holds. Its kind is `unreadable` in every language.
 */
final class UnreadableBreaker extends UnexpectedValueException
{
    /** The kind of the error, in snake_case: the name it has in every language. */
    public function kind(): string
    {
        return 'unreadable';
    }
}
