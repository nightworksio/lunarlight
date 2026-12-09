<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Refused;

/** Why a jar did not keep a cookie. It holds the kind alone: a cookie's value is a session. */
final class JarError extends Refused
{
    /** @internal */
    public function __construct(public readonly JarKind $reason)
    {
        parent::__construct($reason->value, $reason->says());
    }
}
