<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * PHP's `preg_*` functions, where giving up is an exception ({@see PcreFailed}) and no
 * answer.
 *
 * @internal
 */
final class Pcre
{
    /**
     * `text` with every match of `pattern` replaced by `replacement`.
     *
     * @throws PcreFailed
     */
    public static function replaced(
        string $pattern,
        #[SensitiveParameter]
        string $replacement,
        #[SensitiveParameter]
        string $text,
    ): string {
        return preg_replace($pattern, $replacement, $text) ?? self::gaveUp();
    }

    /**
     * `text` with every match of `pattern` replaced by what `replacement` answers for it.
     *
     * @param callable(array<int|string, string>): string $replacement
     *
     * @throws PcreFailed
     */
    public static function replacedBy(
        string $pattern,
        callable $replacement,
        #[SensitiveParameter]
        string $text,
    ): string {
        return preg_replace_callback($pattern, $replacement, $text) ?? self::gaveUp();
    }

    /**
     * The pieces of `text` between the matches of `pattern`, without the empty ones.
     *
     * @return list<string>
     *
     * @throws PcreFailed
     */
    public static function pieces(string $pattern, #[SensitiveParameter] string $text): array
    {
        $pieces = preg_split($pattern, $text, -1, PREG_SPLIT_NO_EMPTY);

        return $pieces === false ? self::gaveUp() : $pieces;
    }

    /**
     * Throws PCRE's reason for the last call.
     *
     * The reason is read before {@see PcreFailed} is named: loading a class can run PCRE
     * itself, a coverage driver's file filter among others, and that resets the reason to
     * "No error".
     *
     * @throws PcreFailed
     */
    private static function gaveUp(): never
    {
        $reason = preg_last_error_msg();

        throw PcreFailed::because($reason);
    }
}
