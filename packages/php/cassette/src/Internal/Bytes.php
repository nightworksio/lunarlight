<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * Bytes, as a cassette writes them: in Base64.
 *
 * @internal
 */
final class Bytes
{
    /**
     * The bytes the standard Base64 `text` holds, or null where it is not written exactly as an
     * encoder writes it: padded, without a space, and with no bit left over that is set. PHP's
     * own strict reading takes all three.
     */
    public static function fromBase64(#[SensitiveParameter] string $text): ?string
    {
        $bytes = base64_decode($text, true);

        return $bytes !== false && base64_encode($bytes) === $text ? $bytes : null;
    }
}
