<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Generator;
use SensitiveParameter;

/**
 * Text written over a literal block as a literal block, where one can hold it, as the Rust crate's
 * edit writes it.
 *
 * An author who wrote a value as a block, a `|` and its lines below it, chose to read it as lines,
 * so a new text is written the same way: at the column the block's lines stood at, with its line
 * ends, and with the comment after its `|` where it has one. The chomping indicator is the one that
 * says how the new text ends: `-` for no line end, none for one, `+` for more. The indentation
 * indicator the block was written with is kept, and one is written where the text's first line
 * that holds anything starts with a space, which would otherwise be read as indentation.
 *
 * A block cannot hold every text. A carriage return in it would read back as a line feed, and a
 * character that does not stand as itself cannot be written at all. Nor is a block written where
 * how it reads depends on what this writer does not know: where the block is not a value of a
 * block mapping or an item of a block sequence whose `-` is on its line, as the document's own
 * value is, since an indentation indicator counts from the column of what holds the block and
 * readers count differently for a document's own value; where an indicator would pass 9; and
 * where blank lines after the block would join a text that keeps its last line ends. Such a text is
 * written as any other is.
 *
 * @internal
 */
final class Block
{
    /** How far a block of no lines writes its lines past what holds it. */
    private const int STEP = 2;

    /**
     * Where the bytes of `text` from the target's start to its block's last line end, and the
     * block that takes their place; null where a block cannot hold `value` there.
     *
     * @return array{int, string}|null
     */
    public static function literal(
        #[SensitiveParameter]
        string $text,
        Found $target,
        #[SensitiveParameter]
        string $value,
    ): ?array {
        $holder = $target->holder;
        if ($holder === null || !Spell::stands(str_replace("\n", '', $value))) {
            return null;
        }
        [$indent, $header] = self::header($text, Walker::own($text, $target->start));
        $line = $header + strcspn($text, "\n\r", $header);
        // A block of no lines says nothing of where its lines start.
        $column = $indent === null ? self::detected($text, $line, $holder) ?? $holder + self::STEP : $holder + $indent;
        $end = self::lastLine($text, $line, $column) ?? $line;
        $body = rtrim($value, "\n");
        $breaks = \strlen($value) - \strlen($body);
        $lines = $body === '' ? [] : explode("\n", $body);
        if ($indent === null && self::spaced($lines)) {
            $indent = $column - $holder;
            if ($indent > 9) {
                return null;
            }
        }
        if ($breaks > 1 || ($breaks === 1 && $lines === [])) {
            if (self::blankAfter($text, $end)) {
                return null;
            }
        }
        $chomping = match (true) {
            $breaks === 0 => '-',
            $breaks === 1 && $lines !== [] => '',
            default => '+',
        };
        $ending = Walker::lineEnd($text);
        $written = '|' . ($indent ?? '') . $chomping . substr($text, $header, $line - $header);
        foreach ($lines as $each) {
            $written .= $ending . ($each === '' ? '' : str_repeat(' ', $column) . $each);
        }
        // The line end after the block's last line is the text's own, and is the text's last break;
        // a block of no lines has none of its own.
        $extra = $lines === [] ? $breaks : max(0, $breaks - 1);
        $written .= str_repeat($ending, $extra);
        // At the end of the text, a reader counts the line end the block's last line does not have,
        // but not an empty line after it: the line end that would follow the block, and end the last
        // of them, is written.
        if ($end === \strlen($text) && $extra > 0) {
            $written .= $ending;
        }

        return [$end, $written];
    }

    /**
     * The indentation indicator of the literal block whose `|` is at byte `at`, and where its
     * indicators end.
     *
     * @return array{?int, int}
     */
    private static function header(#[SensitiveParameter] string $text, int $at): array
    {
        $indent = null;
        $end = $at + 1;
        for ($taken = 0; $taken < 2; $taken++) {
            $character = $text[$end] ?? '';
            if ($character !== '' && str_contains('123456789', $character)) {
                $indent = (int) $character;
            } elseif ($character === '' || !str_contains('+-', $character)) {
                break;
            }
            $end++;
        }

        return [$indent, $end];
    }

    /**
     * The lines of `text` from byte `from`, a line end before each, with where each starts.
     *
     * @return Generator<int, string>
     */
    private static function lines(#[SensitiveParameter] string $text, int $from): Generator
    {
        $at = $from;
        while (true) {
            $skip = match (true) {
                substr($text, $at, 2) === "\r\n" => 2,
                \in_array($text[$at] ?? '', ["\n", "\r"], true) => 1,
                default => 0,
            };
            if ($skip === 0) {
                return;
            }
            $start = $at + $skip;
            $line = substr($text, $start, strcspn($text, "\n\r", $start));
            yield $start => $line;
            $at = $start + \strlen($line);
        }
    }

    /**
     * The column the block whose header line ends at `line` writes its lines at, as a reader detects
     * it: that of its first line holding more than spaces. Null where it has no such line, its first
     * being one that stands no deeper than what holds the block, at `holder`, and so ends it.
     */
    private static function detected(#[SensitiveParameter] string $text, int $line, int $holder): ?int
    {
        foreach (self::lines($text, $line) as $each) {
            if (ltrim($each, ' ') !== '') {
                $column = self::margin($each);

                return $column > $holder ? $column : null;
            }
        }

        return null;
    }

    /** How many spaces `line` starts with. */
    private static function margin(#[SensitiveParameter] string $line): int
    {
        return strspn($line, ' ');
    }

    /**
     * Where the block whose header line ends at `line`, its lines at `column`, ends: past the last of
     * its lines that holds more than its margin. Null where it has none. A line of spaces alone
     * deeper than the margin is one of its lines, and a blank line one only where a line of it
     * follows.
     */
    private static function lastLine(#[SensitiveParameter] string $text, int $line, int $column): ?int
    {
        $last = null;
        foreach (self::lines($text, $line) as $start => $each) {
            if (\strlen($each) > $column && self::margin($each) >= $column) {
                $last = $start + \strlen($each);
            } elseif (ltrim($each, ' ') !== '') {
                break;
            }
        }

        return $last;
    }

    /** Whether the line after the one that ends at `end` is blank, and so would join a kept text. */
    private static function blankAfter(#[SensitiveParameter] string $text, int $end): bool
    {
        foreach (self::lines($text, $end) as $start => $each) {
            return $start < \strlen($text) && trim($each, " \t") === '';
        }

        return false;
    }

    /**
     * Whether the first of `lines` that holds anything starts with a space, which a reader would take
     * for the block's indentation.
     *
     * @param list<string> $lines
     */
    private static function spaced(#[SensitiveParameter] array $lines): bool
    {
        foreach ($lines as $line) {
            if ($line !== '') {
                return $line[0] === ' ';
            }
        }

        return false;
    }
}
