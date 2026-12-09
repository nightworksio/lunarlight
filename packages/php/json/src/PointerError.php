<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use Lunarlight\Bytes\RefusedAt;

/** Why a text is no JSON Pointer, and where: never the text, as a key may be a credential. */
final class PointerError extends RefusedAt
{
    /** @internal */
    public function __construct(public readonly PointerKind $reason, int $at)
    {
        parent::__construct($reason->value, $reason->says(), $at);
    }
}
