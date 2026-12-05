<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

/** The hash of an HMAC. */
enum Hash: string
{
    /**
     * SHA-1. As the hash of an HMAC it is not broken, and it is only for a vendor that offers
     * nothing else.
     */
    case Sha1 = 'sha1';

    case Sha256 = 'sha256';
}
