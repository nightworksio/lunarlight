<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/** Why a VAPID key, contact or token was refused, by its name in every language. */
enum VapidReason: string
{
    /** The key is not an EC key on P-256, which ES256 signs with. */
    case Curve = 'curve';

    /**
     * The key carries no public half beside it, which a token names as `k`. A PKCS#8 or SEC1 key
     * written without its point has to be read from a form that carries it.
     */
    case Unpaired = 'unpaired';

    /** The contact is not a `mailto:` address or an `https:` address, or is too long. */
    case Subject = 'subject';

    /** The push service is not named by an `https` origin, or the origin is too long. */
    case Audience = 'audience';

    /** The token would last less than a second, or longer than a day. */
    case Lifetime = 'lifetime';
}
