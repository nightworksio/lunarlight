<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** What makes a text no idempotency key, by its name in every language. */
enum IdempotencyKeyKind: string
{
    /** It is empty. */
    case Empty = 'empty';
    /** It is longer than 255 bytes. */
    case TooLong = 'too_long';
    /** It holds a byte that is not printable ASCII or a space, a space at an end, or a `"` first. */
    case Character = 'character';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Empty => 'an idempotency key is not empty',
            self::TooLong => 'an idempotency key is at most 255 bytes',
            self::Character => 'an idempotency key is printable ASCII and spaces, with no space at an end and '
                . 'no `"` first',
        };
    }
}
