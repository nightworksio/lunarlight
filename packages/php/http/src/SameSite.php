<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/** Where a cookie may be sent from another site, as its `SameSite` writes it (RFC 6265bis). */
enum SameSite: string
{
    /** Only with a request the site itself started. */
    case Strict = 'Strict';
    /** With a request the site started, and with a top-level navigation to it from elsewhere. */
    case Lax = 'Lax';
    /** With every request. A browser asks for `Secure` beside it. */
    case None = 'None';

    /** The value of a `SameSite` attribute, whatever its case; null for any other. */
    public static function read(#[SensitiveParameter] string $value): ?self
    {
        foreach (self::cases() as $kind) {
            if (strcasecmp($kind->value, $value) === 0) {
                return $kind;
            }
        }

        return null;
    }
}
