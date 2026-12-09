<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/** Why an implementation of the ports could not do what it was asked, by its name in every language. */
enum Failure: string
{
    /** The key is of the right kind, and the implementation refuses it: a point off its curve. */
    case Refused = 'refused';

    /** Nothing can be sealed here: no random bytes, or a form the coding cannot write. */
    case Unsealable = 'unsealable';

    /** What was sealed cannot be opened: sealed under another key, or changed since. */
    case Unsealed = 'unsealed';

    /** The value is longer than the form it is sealed in holds. */
    case TooLong = 'too_long';

    /** What it means, as the end of a sentence about `key`. */
    public function says(#[SensitiveParameter] string $key): string
    {
        return match ($this) {
            self::Refused => "{$key} is refused here",
            self::Unsealable => "nothing can be sealed under {$key} here",
            self::Unsealed => "what was sealed under {$key} cannot be opened",
            self::TooLong => 'the value is longer than it may be to be sealed',
        };
    }
}
