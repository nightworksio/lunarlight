<?php

declare(strict_types=1);

namespace Lunarlight\Json;

/** Why a text is not read, by the name it has in every language. */
enum Reason: string
{
    /** The text ends before the value does. */
    case End = 'end';
    /** A character stands where JSON allows none. */
    case Unexpected = 'unexpected';
    /** A number is not written as JSON writes one. */
    case Number = 'number';
    /** A string holds a backslash that starts no escape. */
    case Escape = 'escape';
    /** An escape names half of a character. */
    case Surrogate = 'surrogate';
    /** A string holds a control character unescaped. */
    case Control = 'control';
    /** Something follows the value. */
    case Trailing = 'trailing';
    /** The text is longer than its limit. */
    case TooLarge = 'too_large';
    /** The text nests deeper than its limit. */
    case TooDeep = 'too_deep';
    /** An object has a key more than once, where its value is asked for. */
    case Repeated = 'repeated';

    /** What it means, as the end of a sentence, with the limit it went past where it has one. */
    public function says(?int $limit): string
    {
        return match ($this) {
            self::End => 'the text ends before the value does',
            self::Unexpected => 'a character stands where JSON allows none',
            self::Number => 'a number is not written as JSON writes one',
            self::Escape => 'a string holds a backslash that starts no escape',
            self::Surrogate => 'an escape names half of a character',
            self::Control => 'a string holds a control character unescaped',
            self::Trailing => 'something follows the value',
            self::TooLarge => "the text is longer than {$limit} bytes",
            self::TooDeep => "the text nests deeper than {$limit}",
            self::Repeated => 'an object has a key more than once',
        };
    }
}
