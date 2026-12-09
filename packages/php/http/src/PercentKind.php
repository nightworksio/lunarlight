<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** What makes a text unreadable to {@see Percent::decodeText()}, by its name in every language. */
enum PercentKind: string
{
    /** A `%` without two hexadecimal digits after it. */
    case Escape = 'escape';
    /** What the text decodes to is no UTF-8. */
    case Text = 'text';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Escape => 'a `%` is not followed by two hexadecimal digits',
            self::Text => 'what the text decodes to is not UTF-8',
        };
    }
}
