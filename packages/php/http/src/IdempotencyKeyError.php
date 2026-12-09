<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/** Why a text is no idempotency key, and the byte it is at. */
final class IdempotencyKeyError extends InvalidArgumentException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly IdempotencyKeyKind $reason,
        /** The byte the fault is at, counted from 0. */
        public readonly int $at,
    ) {
        $this->kind = $reason->value;
        parent::__construct("{$reason->says()}, at byte {$at}");
    }
}
