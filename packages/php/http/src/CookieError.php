<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Refused;

/**
 * Why a cookie could not be written. It holds the kind alone: a cookie's value is a session, and
 * its name may say whose.
 */
final class CookieError extends Refused
{
    /** @internal */
    public function __construct(public readonly CookieKind $reason)
    {
        parent::__construct($reason->value, $reason->says());
    }
}
