<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use SensitiveParameter;

/**
 * Looking along a line, in time that grows with the line and no faster.
 *
 * A line is untrusted input, and a rule that looks ahead from every place it could
 * start reads a line of nothing but such places once for each of them. So whatever
 * reads keys keeps to this:
 *
 * - a look **back** ends at the separator before it, so no two overlap;
 * - a look **ahead** that may answer "no value" ends where another start cannot be,
 *   or after {@see self::LOOK} bytes;
 * - what is longer than that **is** a value. It is read to its end and removed, and
 *   nothing starts within it again.
 *
 * Nothing copies the rest of a line to look at it, for the same reason: a place is an
 * offset into the line it is in.
 *
 * @internal
 */
final class Scan
{
    /**
     * The furthest a look may go and still find no value. No word, placeholder or
     * note about a value is as long.
     */
    public const int LOOK = 128;

    public const string SPACE = " \t";

    public const string BREAK = "\r\n";

    /** Everything else, as `rtrim` takes it. */
    public const string NO_BREAK = "\0..\x09\x0B\x0C\x0E..\xFF";

    /** What a key may have in it. */
    public const string NAME = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-';

    /** What a word ends at. */
    public const string WORD_END = " \t\"'\\";

    /**
     * What is between the quotes at `at`, or after the first where no other follows.
     *
     * In JSON within a string every quote has backslashes before it, and one that is
     * part of a value has more, at any depth. So the first quote says what the others
     * are measured by.
     *
     * @return ?array{int, int}
     */
    public static function quoted(#[SensitiveParameter] string $line, int $at): ?array
    {
        $level = strspn($line, '\\', $at);
        $quote = $line[$at + $level] ?? '';
        if ($quote !== '"' && $quote !== "'") {
            return null;
        }
        $start = $at + $level + 1;
        $length = \strlen($line);
        $from = $start;
        do {
            $end = $from + strcspn($line, $quote, $from);
            $text = substr($line, $from, $end - $from);
            $escapes = \strlen($text) - \strlen(rtrim($text, '\\'));
            $from = $end + 1;
        } while ($end < $length && !self::closes($escapes, $level));
        if ($end < $length) {
            $end -= min($escapes, $level);
        }

        return $end > $start ? [$start, $end] : null;
    }

    /**
     * Where the list or the object at `at` ends, or the end of the line where it does
     * not.
     *
     * One look at each byte and a few numbers to remember, so how deep it goes costs
     * nothing. A bracket in a string does not count.
     */
    public static function balanced(#[SensitiveParameter] string $line, int $at): int
    {
        $length = \strlen($line);
        $depth = $escapes = 0;
        $level = $within = null;
        while (($next = $at + strcspn($line, "\\\"'[]{}", $at)) < $length) {
            $escapes = $next === $at ? $escapes : 0;
            $at = $next + 1;
            $byte = $line[$next];
            if ($byte === '\\') {
                ++$escapes;
                continue;
            }
            if ($byte === '"' || $byte === "'") {
                if ($within === null || $within === $byte) {
                    $level ??= $escapes;
                    if ($byte === '"' && $escapes < $level) {
                        // The string that all of this is in ends here.
                        return $next - $escapes;
                    }
                    if ($escapes >= $level && self::closes($escapes, $level)) {
                        $within = $within === null ? $byte : null;
                    }
                }
            } elseif ($within === null) {
                $depth = $byte === '[' || $byte === '{' ? $depth + 1 : max(0, $depth - 1);
                if ($depth === 0) {
                    return $at;
                }
            }
            $escapes = 0;
        }

        return $length;
    }

    /**
     * Whether a quote with `escapes` before it is one of those that stand around a
     * value at `level`, or around the string that value is written in.
     */
    private static function closes(int $escapes, int $level): bool
    {
        return $escapes < $level || $escapes % (2 * ($level + 1)) === $level;
    }
}
