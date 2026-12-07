<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use RuntimeException;

/**
 * Why a delivery cannot be signed under a scheme: the scheme signs nothing, the key does not fit
 * it, or the delivery lacks what it signs. It names no key, and nothing the delivery holds.
 */
final class Unsigned extends RuntimeException
{
    /** @internal */
    public function __construct(public readonly UnsignedReason $reason)
    {
        parent::__construct($reason->message());
    }
}
