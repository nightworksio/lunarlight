<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/** Why a key could not be read, by its name in every language. */
enum Reason: string
{
    /** The text is not one PEM block with a label this reader takes. */
    case Armour = 'armour';

    /** The bytes are not DER of the structure the key is written in, or a member of a JWK is not base64url. */
    case Encoding = 'encoding';

    /** The text is not a JWK: not a JSON object, or without a member its key type needs. */
    case Json = 'json';

    /** The key is of an algorithm, a curve or a type that is not read here. */
    case Unsupported = 'unsupported';

    /**
     * The key is written correctly and cannot be a key: a coordinate or a private value of the
     * wrong length, a zero modulus, an empty secret.
     */
    case Invalid = 'invalid';

    /** The text, or the key in it, is larger than is read. */
    case TooLarge = 'too_large';

    /** The reason's name, in `snake_case`: the same in every language, whatever the message is worded as. */
    public function kind(): string
    {
        return $this->value;
    }

    /** What the reason means, as the end of a sentence. */
    public function says(): string
    {
        return match ($this) {
            self::Armour => 'it is not one PEM block of a key, with nothing around it but whitespace',
            self::Encoding => 'its bytes are not written as the structure of a key is',
            self::Json => 'it is not a JWK of a key type with every member that type needs',
            self::Unsupported => 'it is of an algorithm, a curve or a type that is not read here',
            self::Invalid => 'a value in it has a length or a size that no key of its type has',
            self::TooLarge => 'it is larger than a key is read',
        };
    }
}
