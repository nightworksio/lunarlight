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
        return preg_replace($pattern, $replacement, $text) ?? throw PcreFailed::last();
    }

    /**
     * `text` with every match of `pattern` replaced by what `replacement` answers for it.
     *
     * @param callable(array<int|string, string>): string $replacement
     *
     * @throws PcreFailed
     */
    public static function replacedBy(string $pattern, callable $replacement, #[SensitiveParameter] string $text): string
    {
        return preg_replace_callback($pattern, $replacement, $text) ?? throw PcreFailed::last();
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

        return $pieces === false ? throw PcreFailed::last() : $pieces;
    }
}
