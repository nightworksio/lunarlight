<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\RefusedAt;

/** Why a text is no host name: the first fault from the left, and the byte it is at. */
final class HostNameError extends RefusedAt
{
    /** @internal */
    public function __construct(public readonly HostNameFault $fault, int $at)
    {
        parent::__construct($fault->value, $fault->says(), $at);
    }
}
