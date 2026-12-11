<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\RefusedAt;

/**
 * Why a header cannot be written as one header, and the byte of its name or its value the fault is
 * at. It holds neither: the value may be a credential, and the name be made of one.
 */
final class HeaderError extends RefusedAt
{
    /** @internal */
    public function __construct(public readonly HeaderKind $reason, int $at)
    {
        parent::__construct($reason->value, $reason->says(), $at);
    }
}
