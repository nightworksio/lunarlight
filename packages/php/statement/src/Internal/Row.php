<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * A row of a delimited file: the line it starts on, and its cells.
 *
 * @internal
 */
final class Row
{
    /** @param list<string> $cells */
    public function __construct(public readonly int $line, #[SensitiveParameter] public array $cells = []) {}

    /**
     * The rows of `text`, its cells cut at `delimiter`, held to the limits. A cell may be
     * wrapped in double quotes, and then holds the delimiter, a line break or a doubled quote as
     * text. A quote opens a cell only at its very start: one further in is an inch mark or a
     * typing error, and is kept as written.
     *
     * Every character that means anything here is ASCII, so the text is cut byte by byte: a
     * character of several bytes is only ever part of a cell, and is counted as its bytes.
     *
     * @return list<self>
     */
    public static function all(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        string $delimiter,
        Limits $limits,
    ): array {
        $found = [];
        $row = new self(1);
        $cell = '';
        // Whether the reader is inside quotes, and whether this cell opened with one.
        [$quoted, $opened] = [false, false];
        [$line, $length, $held] = [1, 0, 0];
        $size = \strlen($text);
        for ($at = 0; $at < $size; ++$at) {
            $glyph = $text[$at];
            ++$length;
            if ($glyph === "\n") {
                ++$line;
            }
            if ($quoted) {
                if ($glyph === '"' && ($text[$at + 1] ?? '') === '"') {
                    $cell .= '"';
                    ++$held;
                    // The second quote is taken with the first, and counts toward no line, as
                    // the Rust reader counts it.
                    ++$at;
                } elseif ($glyph === '"') {
                    $quoted = false;
                } else {
                    $cell .= $glyph;
                    ++$held;
                }
            } elseif ($glyph === '"' && $cell === '' && !$opened) {
                [$quoted, $opened] = [true, true];
            } elseif ($glyph === $delimiter || $glyph === "\n") {
                if ($glyph === "\n" && str_ends_with($cell, "\r")) {
                    $cell = substr($cell, 0, -1);
                }
                $row->cells[] = $cell;
                [$cell, $held, $opened] = ['', 0, false];
                if ($glyph === "\n") {
                    $found[] = $row;
                    $row = new self($line);
                    $length = 0;
                }
            } else {
                $cell .= $glyph;
                ++$held;
            }
            if (\count($found) > $limits->lines) {
                throw Refused::tooManyLines($limits->lines);
            }
            if ($length > $limits->line) {
                throw Refused::lineTooLong($row->line, $limits->line);
            }
            if ($held > $limits->field) {
                throw Refused::fieldTooLong($row->line, $limits->field);
            }
        }
        if ($quoted) {
            throw Refused::malformed($row->line);
        }
        if ($cell !== '' || $row->cells !== [] || $opened) {
            $row->cells[] = $cell;
            $found[] = $row;
        }
        if (\count($found) > $limits->lines) {
            throw Refused::tooManyLines($limits->lines);
        }

        return $found;
    }

    /** Whether every cell is blank. */
    public function blank(): bool
    {
        return Lists::all(
            $this->cells,
            static fn(#[SensitiveParameter] string $cell): bool => Text::trim($cell) === '',
        );
    }

    /** The cell at `index`, or the empty text where the row is shorter. */
    public function cell(int $index): string
    {
        return $this->cells[$index] ?? '';
    }
}
