<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** What makes a header one that cannot be written as one header, by its name in every language. */
enum HeaderKind: string
{
    /**
     * Its name is no token of RFC 9110: empty, or holding a byte that is not a letter, a digit or one
     * of ``!#$%&'*+-.^_`|~``.
     */
    case Name = 'name';
    /**
     * Its value is no field-value of RFC 9110 in ASCII: it holds a control byte other than a tab, a
     * space or a tab at either end, or a byte past ASCII.
     */
    case Value = 'value';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Name => "a header's name is a token of RFC 9110",
            self::Value => "a header's value is ASCII, with no control byte but a tab and no white space at either end",
        };
    }
}
