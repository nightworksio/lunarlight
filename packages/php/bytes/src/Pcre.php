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
     * `text` with every match of `pattern` replaced by what `replacement` answers for it, handed
     * each match as `preg_replace_callback` hands it.
     *
     * The matches are found first and replaced in a `foreach`: `preg_replace_callback` keeps its
     * own frame in a trace thrown from `replacement`, with the whole text in it.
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
        if (preg_match_all($pattern, $text, $sets, PREG_SET_ORDER | PREG_OFFSET_CAPTURE) === false) {
            self::gaveUp();
        }
        $replaced = '';
        $at = 0;
        foreach ($sets as $set) {
            $found = [];
            foreach ($set as $group => [$part]) {
                $found[$group] = $part;
            }
            [$whole, $start] = $set[0];
            $replaced .= substr($text, $at, $start - $at) . $replacement($found);
            $at = $start + \strlen($whole);
        }

        return $replaced . substr($text, $at);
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
     * Where the first match of `pattern` in `text` starts, in bytes, or null where there is none.
     *
     * @throws PcreFailed
     */
    public static function at(string $pattern, #[SensitiveParameter] string $text): ?int
    {
        $matched = preg_match($pattern, $text, $found, PREG_OFFSET_CAPTURE);

        return $matched === false ? self::gaveUp() : ($found[0][1] ?? null);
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
