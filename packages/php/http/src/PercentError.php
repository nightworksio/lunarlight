<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\RefusedAt;

/**
 * Why a text could not be decoded, and the byte it is at: never the text, as a value in a URL may
 * be a credential.
 */
final class PercentError extends RefusedAt
{
    /** @internal */
    public function __construct(public readonly PercentKind $reason, int $at)
    {
        parent::__construct($reason->value, $reason->says(), $at);
    }
}
