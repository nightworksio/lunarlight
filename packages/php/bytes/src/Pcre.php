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
     * Each match is found from where the one before it ended and replaced at once, so no more
     * than one match is held whatever the length of the text: holding them all first takes some
     * hundred bytes for every byte of a text of escapes, and a text too large for that ends the
     * process with the start of it in the fatal error's backtrace. `preg_replace_callback` is no
     * way out, as it keeps its own frame in a trace thrown from `replacement`, with the whole
     * text in it. A pattern that matches nothing at a place is refused rather than walked on
     * from, as where to go on from a match of nothing is the caller's to say.
     *
     * @param callable(array<int|string, string>): string $replacement
     *
     * @throws PcreFailed where PCRE gives up, or `pattern` matches nothing at a place
     */
    public static function replacedBy(
        string $pattern,
        callable $replacement,
        #[SensitiveParameter]
        string $text,
    ): string {
        $replaced = '';
        $at = 0;
        $matched = preg_match($pattern, $text, $set, PREG_OFFSET_CAPTURE);
        while ($matched === 1 && $set[0][0] !== '') {
            [$whole, $start] = $set[0];
            $found = [];
            foreach ($set as $group => [$part]) {
                $found[$group] = $part;
            }
            $replaced .= substr($text, $at, $start - $at) . $replacement($found);
            $at = $start + \strlen($whole);
            $matched = preg_match($pattern, $text, $set, PREG_OFFSET_CAPTURE, $at);
        }
        if ($matched === 1) {
            throw PcreFailed::because('the pattern matched nothing at a place');
        }

        return $matched === false ? self::gaveUp() : $replaced . substr($text, $at);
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
     * The first pieces of `text` between the matches of `pattern`, without the empty ones: at
     * most `most`, the last of which holds the rest of the text where there are more. Only the
     * pieces asked for are held.
     *
     * @param positive-int $most
     *
     * @return list<string>
     *
     * @throws PcreFailed
     */
    public static function firstPieces(string $pattern, #[SensitiveParameter] string $text, int $most): array
    {
        $pieces = preg_split($pattern, $text, $most, PREG_SPLIT_NO_EMPTY);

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
     * What the first group of `pattern` holds in each match in `text`, in their order, and nothing
     * for a match where the group took no part.
     *
     * @return list<string>
     *
     * @throws PcreFailed
     */
    public static function groups(string $pattern, #[SensitiveParameter] string $text): array
    {
        return preg_match_all($pattern, $text, $found) === false ? self::gaveUp() : $found[1];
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
