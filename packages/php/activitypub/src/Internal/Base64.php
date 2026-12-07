<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use SensitiveParameter;

/**
 * Standard base64, as a signature and a digest are carried in a header.
 *
 * @internal
 */
final class Base64
{
    /**
     * The bytes of the base64 `text`, where it is written exactly as an encoder writes it: a
     * second spelling of a signature would be a second signature to whatever remembers the ones it
     * has seen.
     */
    public static function decoded(#[SensitiveParameter] string $text): ?string
    {
        $decoded = base64_decode($text, true);

        return \is_string($decoded) && base64_encode($decoded) === $text ? $decoded : null;
    }
}
