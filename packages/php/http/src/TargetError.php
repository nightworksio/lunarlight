<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/** Why a target is not in the normal form, and where: never the target, as a query may carry a token. */
final class TargetError extends InvalidArgumentException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly TargetKind $reason,
        /** The byte of the target the fault is at, counted from 0. */
        public readonly int $at,
    ) {
        $this->kind = $reason->value;
        parent::__construct("{$reason->says()}, at byte {$at}");
    }
}
