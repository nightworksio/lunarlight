<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/** Why an implementation of the ports could not do what it was asked, by its name in every language. */
enum Failure: string
{
    /**
     * The key is of the right kind, and the implementation refuses it: a point off its curve, or
     * a scalar that is zero or not below its order, whether it was handed over to agree or to seal.
     */
    case Refused = 'refused';

    /** Nothing can be sealed here: no random bytes for it. */
    case Unsealable = 'unsealable';

    /** What was sealed cannot be opened: sealed under another key, or changed since. */
    case Unsealed = 'unsealed';

    /** The value is longer than the form it is sealed in holds. */
    case TooLong = 'too_long';

    /**
     * The coding asked for cannot be written: records of fewer than 18 bytes, or a key id longer
     * than the 255 bytes the one byte of its length counts. It says nothing of the key or the
     * host, so it is told apart from a host that cannot seal.
     */
    case Uncodable = 'uncodable';

    /** What it means, as the end of a sentence about `key`. */
    public function says(#[SensitiveParameter] string $key): string
    {
        return match ($this) {
            self::Refused => "{$key} is refused here: its size, or a number in it, is not one this implementation "
                . 'signs, verifies, agrees or seals with',
            self::Unsealable => "nothing can be sealed under {$key} here",
            self::Unsealed => "what was sealed under {$key} cannot be opened: it was sealed under another key, "
                . 'for another purpose or bound to other data, or changed since',
            self::TooLong => 'the value is longer than the ' . Coding::MOST_PUSH_BYTES
                . ' bytes it may have to be sealed',
            self::Uncodable => 'a body is coded in records of at least 18 bytes, under a key id of at most 255 bytes',
        };
    }
}
