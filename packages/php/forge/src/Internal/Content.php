<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use SensitiveParameter;

/**
 * A file's content as every forge reads and writes it: base64, as an encoder writes it.
 *
 * @internal
 */
final class Content
{
    /**
     * The bytes `text` holds as base64, which GitHub breaks into lines, and the forge said are
     * `size` long.
     *
     * Only base64 as an encoder writes it is read, padded and with nothing in the bits past the
     * last byte, as the Rust crate reads it, so that the twins read the same answers.
     *
     * @throws \Lunarlight\Forge\ForgeError {@see \Lunarlight\Forge\Kind::Malformed} where it is
     *                                      not base64, or holds another length
     */
    public static function decoded(#[SensitiveParameter] string $text, int $size): string
    {
        $joined = str_replace(["\n", "\r"], '', $text);
        $bytes = base64_decode($joined, true);
        if (!\is_string($bytes) || base64_encode($bytes) !== $joined) {
            throw Read::malformed();
        }

        return self::sized($bytes, $size);
    }

    /**
     * `bytes`, whose length the forge said was `size`.
     *
     * @throws \Lunarlight\Forge\ForgeError {@see \Lunarlight\Forge\Kind::Malformed} where it is
     *                                      another length
     */
    public static function sized(#[SensitiveParameter] string $bytes, int $size): string
    {
        return \strlen($bytes) === $size ? $bytes : throw Read::malformed();
    }
}
