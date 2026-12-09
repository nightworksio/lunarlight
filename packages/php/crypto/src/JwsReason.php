<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/** Why a token is refused before or while its signature is checked, by its name in every language. */
enum JwsReason: string
{
    /**
     * The token is not in its form: longer than is read, not three parts, a part that is not
     * base64url, or a header that is not a JSON object; or, once its key is found, a signature
     * longer than any algorithm makes.
     */
    case Malformed = 'malformed';

    /** The header names an algorithm that is not accepted, or none, or marks a member as critical. */
    case Algorithm = 'algorithm';

    /** The header names a key the set does not hold, or names none where the set holds more than one. */
    case UnknownKey = 'unknown_key';

    /** The key that was found is not one for the algorithm: of another kind, or its `alg` or `use` says otherwise. */
    case UnfitKey = 'unfit_key';

    /** The key that was named cannot be used: the set passed it over, or the verifier refuses it. */
    case UnusableKey = 'unusable_key';

    /** The signature is not the key's signature of what the token signs. */
    case WrongSignature = 'wrong_signature';
}
