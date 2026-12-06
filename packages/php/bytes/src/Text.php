<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * Text read as Unicode reads it: its white space is Unicode's White_Space, which PHP's
 * `trim()` and `\s` without `/u` are not.
 *
 * @internal
 */
final class Text
{
    /**
     * `text`, which is UTF-8, without the white space of Unicode around it.
     *
     * @throws PcreFailed where it is no UTF-8
     */
    public static function trimmed(#[SensitiveParameter] string $text): string
    {
        return Pcre::replaced('/^\p{White_Space}+|\p{White_Space}+$/uD', '', $text);
    }

    /**
     * The words of `text`, which is UTF-8, between runs of the white space of Unicode.
     *
     * @return list<string>
     *
     * @throws PcreFailed where it is no UTF-8
     */
    public static function words(#[SensitiveParameter] string $text): array
    {
        return Pcre::pieces('/\p{White_Space}+/u', $text);
    }

    /**
     * What stands before the first `separator` in `text` and what stands after it, or nothing
     * where it is not there.
     *
     * @return ?array{string, string}
     */
    public static function cut(#[SensitiveParameter] string $text, string $separator): ?array
    {
        $at = strpos($text, $separator);

        return $at === false ? null : [substr($text, 0, $at), substr($text, $at + \strlen($separator))];
    }
}
