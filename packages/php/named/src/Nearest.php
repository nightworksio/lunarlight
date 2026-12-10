<?php

declare(strict_types=1);

namespace Lunarlight\Named;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * The known name a misspelt one most likely meant: `newcode` is `newCode`, `tress` is `trees`.
 *
 * A tool that refuses a name it does not know helps most by saying which known name was meant. A
 * name is close enough when it is a few edits away, and a name close to nothing has no
 * suggestion, since a far guess misleads more than none.
 *
 * Every count here is of characters, Unicode scalar values, and never of bytes: `ééé` is three
 * characters and six bytes, and a budget counted in bytes would let a name of accented letters
 * drift twice as far as a name of ASCII. A text is read as UTF-8, with each piece that is none as
 * U+FFFD, as the Rust crate holds every text.
 */
final class Nearest
{
    /**
     * The name of `known` that `name` most likely meant: the one fewest edits from it, within what
     * `budget` allows `name` ({@see Budget::standard()} where none is given), or null where no
     * name is that near.
     *
     * Letters are compared without their case, ASCII's alone: a name typed in another case is the
     * commonest slip there is, and Unicode's full folding differs with the version of Unicode each
     * language has, and would give each another answer. Where two names are equally near, one that
     * `name` is the start of wins, compared without ASCII's case: whoever typed `Ki` meant `KiB` and
     * not `kB`, since the letters typed are the ones meant and the slip is in what was left out. Of
     * names still equal, the first in `known` is the one: the caller orders `known` to say which it
     * would rather suggest. The name is answered as `known` writes it.
     *
     * No name is compared further than the budget: one whose length alone differs by more is
     * passed over uncounted, and a count stops once every way on is over it, so a long name costs
     * no more than the known names it is near.
     *
     * @param iterable<string> $known
     */
    public static function to(
        #[SensitiveParameter]
        string $name,
        #[SensitiveParameter]
        iterable $known,
        ?Budget $budget = null,
    ): ?string {
        $asked = self::folded($name);
        $most = ($budget ?? Budget::standard())->allowed(\count($asked));
        // The name found, how many edits it is from `name`, and whether `name` is the start of it.
        $found = null;
        foreach ($known as $candidate) {
            $letters = self::folded($candidate);
            if (abs(\count($asked) - \count($letters)) > $most) {
                continue;
            }
            $edits = self::within($asked, $letters, $most);
            if ($edits === null) {
                continue;
            }
            $begun = \array_slice($letters, 0, \count($asked)) === $asked;
            // Of names equally near, one `name` begins wins over one it does not, as `KiB` over `kB`
            // for `Ki`.
            if ($found !== null && $edits === $found[1] && ($found[2] || !$begun)) {
                continue;
            }
            $found = [$candidate, $edits, $begun];
            // After a name `name` begins, only a nearer one is taken, so the first of equals stays;
            // after any other, an equally near one that `name` begins is taken too. None is nearer
            // than none at all, and a name of none is one `name` begins.
            if ($edits === 0) {
                break;
            }
            $most = $begun ? $edits - 1 : $edits;
        }

        return $found[0] ?? null;
    }

    /**
     * How many characters must be inserted, removed or replaced to make `one` into `other`: their
     * Levenshtein distance, in characters. Case counts: `a` and `A` are one edit apart.
     */
    public static function edits(#[SensitiveParameter] string $one, #[SensitiveParameter] string $other): int
    {
        $one = self::characters($one);
        $other = self::characters($other);

        return self::within($one, $other, max(\count($one), \count($other))) ?? PHP_INT_MAX;
    }

    /**
     * The characters of `text`, as UTF-8 reads them.
     *
     * @return list<string>
     *
     * @internal
     */
    public static function characters(#[SensitiveParameter] string $text): array
    {
        return Pcre::pieces('//u', Utf8::lossy($text));
    }

    /**
     * The characters of `name`, each ASCII capital as its small letter: `strtolower` folds ASCII
     * alone, whatever the locale.
     *
     * @return list<string>
     */
    private static function folded(#[SensitiveParameter] string $name): array
    {
        return self::characters(strtolower($name));
    }

    /**
     * The Levenshtein distance between `one` and `other`, where it is at most `most`.
     *
     * @param list<string> $one
     * @param list<string> $other
     */
    private static function within(
        #[SensitiveParameter]
        array $one,
        #[SensitiveParameter]
        array $other,
        int $most,
    ): ?int {
        // One row of the table, overwritten in place: before a cell is written it holds the value
        // above it.
        $row = range(0, \count($other));
        foreach ($one as $at => $left) {
            $diagonal = $at;
            $before = $at + 1;
            $least = $before;
            $row[0] = $before;
            foreach ($other as $column => $right) {
                $above = $row[$column + 1];
                $value = min($diagonal + ($left === $right ? 0 : 1), $before + 1, $above + 1);
                $diagonal = $above;
                $before = $value;
                $row[$column + 1] = $value;
                $least = min($least, $value);
            }
            // No cell of a row is less than the least of the row before, so once every cell of
            // one is over the bound, so is the end.
            if ($least > $most) {
                return null;
            }
        }
        $edits = $row[\count($other)];

        return $edits <= $most ? $edits : null;
    }
}
