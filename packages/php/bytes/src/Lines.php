<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * The line of a text a byte is on, from 1, as every reader here names the line of a refusal: a
 * line ends at `\n`, `\r\n` or `\r`, and a `\r` whose `\n` follows is one end with it, so the byte
 * between the two is still on the line they end.
 *
 * {@see Lines::lineOf()} counts the ends before one byte, for a reader that names one line, as a
 * refusal does. A reader that names many keeps the bytes each line starts at, found once, and
 * finds a line among them by halving, so that naming a line does not cost the length of the text
 * each time.
 *
 * @internal
 */
final readonly class Lines
{
    /** @param list<int> $starts the byte each line but the first starts at, in order */
    private function __construct(
        #[SensitiveParameter]
        private array $starts,
    ) {}

    /** The lines of `text`. */
    public static function of(#[SensitiveParameter] string $text): self
    {
        $starts = [];
        $length = \strlen($text);
        $at = strcspn($text, "\r\n");
        while ($at < $length) {
            $at += $text[$at] === "\r" && substr($text, $at + 1, 1) === "\n" ? 2 : 1;
            $starts[] = $at;
            $at += strcspn($text, "\r\n", $at);
        }

        return new self($starts);
    }

    /** The line the byte `at` is on. */
    public function line(int $at): int
    {
        // How many lines start at or before `at`: the first start past it, found by halving.
        $low = 0;
        $high = \count($this->starts);
        while ($low < $high) {
            $middle = ($low + $high) >> 1;
            if ($this->starts[$middle] <= $at) {
                $low = $middle + 1;
            } else {
                $high = $middle;
            }
        }

        return $low + 1;
    }

    /** The line of `text` the byte `at` is on, counted once. */
    public static function lineOf(#[SensitiveParameter] string $text, int $at): int
    {
        $before = substr($text, 0, $at);

        // A `\r` whose `\n` follows is one end with it, even where the `\n` is the byte itself.
        return 1 + substr_count($before, "\n") + substr_count($before, "\r")
            - substr_count(substr($text, 0, $at + 1), "\r\n");
    }
}
