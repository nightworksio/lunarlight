<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

/** The kind of a refusal to sign, by the name it has in every language. */
enum UnsignedReason: string
{
    /** The scheme signs nothing: its vendor sends a token, which is the key as it is. */
    case Presented = 'presented';

    /**
     * The key is not of the kind the scheme signs with: a shared secret for one that signs with a
     * private key, or the other way round.
     */
    case WrongKey = 'wrong_key';

    /** The key is not written as the scheme writes keys, is empty, or cannot be signed with. */
    case UnusableKey = 'unusable_key';

    /** The scheme signs the address the delivery is sent to, and none was given. */
    case Unaddressed = 'unaddressed';

    /**
     * The scheme signs an id, and none was given, or it was empty or held a full stop, which would
     * let the signature cover another time and body.
     */
    case NoId = 'no_id';

    /** The scheme signs the id of the key, and the key has none. */
    case NoKeyId = 'no_key_id';

    /** The time is before 1970, which no scheme writes. */
    case Time = 'time';

    /** The scheme writes its signature as text, which a signature is not. */
    case Encoding = 'encoding';

    /**
     * The scheme names its signatures by a label that no delivery can carry, so none it signs
     * would be accepted.
     */
    case Label = 'label';

    /**
     * A header it would write cannot be written as one header, as {@see \Lunarlight\Http\Headers::unwritable()}
     * says: the delivery's id, the key's id or the scheme's header names, prefix and label hold a line
     * break or another control character but a tab, a space or a tab at either end of a value, or a
     * byte past ASCII. A line break would write a header of its own, and a byte past ASCII is sent
     * otherwise by each client. So is a key's id that holds a `,` or a `=`, which the header of
     * settings it is written into would read as a setting of its own.
     */
    case Unwritable = 'unwritable';

    /** @internal {@see Unsigned} says it. */
    public function message(): string
    {
        return match ($this) {
            self::Presented => 'the scheme signs nothing',
            self::WrongKey => 'the key is not of the kind the scheme signs with',
            self::UnusableKey => 'the key cannot be used',
            self::Unaddressed => 'the scheme signs the address, and none was given',
            self::NoId => 'the scheme signs an id, and none that can be signed was given',
            self::NoKeyId => 'the scheme signs the id of the key, and the key has none',
            self::Time => 'the time is before 1970',
            self::Encoding => 'the scheme writes its signature as text',
            self::Label => 'the scheme names its signatures by a label no delivery can carry',
            self::Unwritable => 'a header it would write cannot be written as one header',
        };
    }
}
