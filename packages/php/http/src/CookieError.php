<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/**
 * Why a cookie could not be written. It holds the kind alone: a cookie's value is a session, and
 * its name may say whose.
 */
final class CookieError extends InvalidArgumentException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(public readonly CookieKind $reason)
    {
        $this->kind = $reason->value;
        parent::__construct($reason->says());
    }
}
