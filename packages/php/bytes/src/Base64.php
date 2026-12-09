<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * Base64 read as an encoder writes it, as the TypeScript bytes package's `fromBase64` reads it, so
 * that every language takes and refuses the same texts.
 *
 * @internal
 */
final class Base64
{
    /**
     * The bytes the standard Base64 `text` holds, or null where it is not written exactly as an
     * encoder writes it: in the standard alphabet, padded, without a space, and with no bit left
     * over that is set. Read any looser, one signature or one body has many spellings, and a
     * second spelling of a signature is a second signature to whatever remembers the ones it has
     * seen.
     */
    public static function decoded(#[SensitiveParameter] string $text): ?string
    {
        $bytes = base64_decode($text, true);

        return \is_string($bytes) && base64_encode($bytes) === $text ? $bytes : null;
    }
}
