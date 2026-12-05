<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

/**
 * What proves the delivery.
 *
 * @internal
 */
enum Algorithm
{
    case HmacSha1;

    case HmacSha256;

    case Ed25519;

    /** Ed25519 over the SHA-256 of the content, not over the content. */
    case Ed25519OfSha256;

    /** The key itself, sent along. */
    case Token;
}
