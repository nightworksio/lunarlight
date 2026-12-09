<?php

declare(strict_types=1);

namespace Lunarlight\Config\Internal;

use Lunarlight\Config\ConfigError;
use Lunarlight\Config\Limits;
use Lunarlight\Config\Reason;
use SensitiveParameter;

/**
 * The lines of a file, as the Rust crate reads them: a line ends at `\n`, a `\r` before which is
 * part of its end, and a lone `\r` is a character of its line.
 *
 * @internal
 */
final class Lines
{
    /**
     * Every line of `text` that holds a byte, each as where it starts, where its text ends before
     * its line end, and where the next starts.
     *
     * @return list<array{int, int, int}>
     *
     * @throws ConfigError `too_large` for a text past the limits, `too_many_lines` at the first line
     *                     past them
     */
    public static function of(#[SensitiveParameter] string $text, Limits $limits): array
    {
        if (\strlen($text) > $limits->bytes) {
            throw new ConfigError(Reason::TooLarge, $text, $limits->bytes, $limits->bytes);
        }
        $lines = [];
        $start = 0;
        $length = \strlen($text);
        while ($start < $length) {
            if (\count($lines) === $limits->lines) {
                throw new ConfigError(Reason::TooManyLines, $text, $start, $limits->lines);
            }
            $break = strpos($text, "\n", $start);
            $end = $break === false ? $length : $break + 1;
            $ended = $break !== false && $break > $start && $text[$break - 1] === "\r";
            $content = $break === false ? $length : ($ended ? $break - 1 : $break);
            $lines[] = [$start, $content, $end];
            $start = $end;
        }

        return $lines;
    }

    /** The line end of the text's first line, `\r\n` or `\n`, or `\n` for a text of one line. */
    public static function end(#[SensitiveParameter] string $text): string
    {
        $break = strpos($text, "\n");

        return $break !== false && $break > 0 && $text[$break - 1] === "\r" ? "\r\n" : "\n";
    }

    /** Whether `text` holds a line end of any kind, which what is written into one line cannot. */
    public static function breaks(#[SensitiveParameter] string $text): bool
    {
        return strpbrk($text, "\n\r") !== false;
    }

    /**
     * Where a line that is taken out starts: where it starts, or, for a last line with no line end,
     * where the line end before it starts.
     */
    public static function removedFrom(#[SensitiveParameter] string $text, int $start, int $end): int
    {
        if ($end < \strlen($text) || str_ends_with($text, "\n")) {
            return $start;
        }
        $before = substr($text, 0, $start);
        if (str_ends_with($before, "\r\n")) {
            return $start - 2;
        }

        return str_ends_with($before, "\n") ? $start - 1 : $start;
    }
}
