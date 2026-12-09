<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\RefusedAt;

/** Why a text is no idempotency key, and the byte it is at. */
final class IdempotencyKeyError extends RefusedAt
{
    /** @internal */
    public function __construct(public readonly IdempotencyKeyKind $reason, int $at)
    {
        parent::__construct($reason->value, $reason->says(), $at);
    }
}
