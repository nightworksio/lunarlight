<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Webhook\Encoding;
use SensitiveParameter;

/**
 * Reading what is written in an encoding, in the one way it can be written.
 *
 * PHP's own decoders take more than one spelling of the same bytes, and a delivery that one
 * language accepts and another refuses is a bug.
 *
 * @internal
 */
final class Text
{
    public static function decoded(Encoding $encoding, #[SensitiveParameter] string $written): ?string
    {
        return match ($encoding) {
            Encoding::Text => $written,
            Encoding::Hex => self::unhex($written),
            Encoding::Base64 => self::unbase64($written),
        };
    }

    /**
     * What is before the first `separator` in `text` and what is after it, or nothing where it is not there.
     *
     * @return ?array{string, string}
     */
    public static function cut(#[SensitiveParameter] string $text, string $separator): ?array
    {
        $found = strpos($text, $separator);

        return $found === false ? null : [substr($text, 0, $found), substr($text, $found + \strlen($separator))];
    }

    /** What is written in the base64 of a URL, without padding. */
    public static function unbase64url(#[SensitiveParameter] string $written): ?string
    {
        $bytes = base64_decode(strtr($written, '-_', '+/'), true);
        $again = strtr(rtrim(base64_encode((string) $bytes), '='), '+/', '-_');

        return $bytes !== false && hash_equals($again, $written) ? $bytes : null;
    }

    private static function unbase64(#[SensitiveParameter] string $written): ?string
    {
        $bytes = base64_decode($written, true);

        return $bytes !== false && hash_equals(base64_encode($bytes), $written) ? $bytes : null;
    }

    private static function unhex(#[SensitiveParameter] string $written): ?string
    {
        $length = \strlen($written);
        $bytes = $length % 2 === 0 && strspn($written, '0123456789abcdefABCDEF') === $length
            ? hex2bin($written)
            : false;

        return $bytes === false ? null : $bytes;
    }
}
