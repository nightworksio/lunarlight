<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\RefusedAt;

/** Why a target is not in the normal form, and where: never the target, as a query may carry a token. */
final class TargetError extends RefusedAt
{
    /** @internal */
    public function __construct(public readonly TargetKind $reason, int $at)
    {
        parent::__construct($reason->value, $reason->says(), $at);
    }
}
