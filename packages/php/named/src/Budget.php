<?php

declare(strict_types=1);

namespace Lunarlight\Named;

use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;
use SensitiveParameter;

/**
 * How many edits a misspelt name may be from a known one and still be taken for it: one edit for
 * every `lettersPerEdit` characters of the misspelt name, and never fewer than `fewest`.
 *
 * A short name has few letters to go wrong, so a share of its length alone would allow it none,
 * and `fewest` lets a two-letter name still find its one-letter slip. A long name has room for
 * more slips, and a share of its length lets it have them.
 */
final readonly class Budget
{
    /** The fewest edits {@see Budget::standard()} allows any name. */
    public const int FEWEST = 1;

    /** How many characters of a name each further edit of {@see Budget::standard()} takes. */
    public const int LETTERS_PER_EDIT = 3;

    /**
     * @param int<0, max> $fewest
     * @param int<0, max> $lettersPerEdit
     */
    private function __construct(private int $fewest, private int $lettersPerEdit) {}

    /**
     * One edit, or one for every three characters of a longer name: a slip in a short name, and a
     * few in a long one, but not a name that shares only some of its letters.
     */
    public static function standard(): self
    {
        return new self(self::FEWEST, self::LETTERS_PER_EDIT);
    }

    /**
     * A budget of `fewest` edits, or one for every `lettersPerEdit` characters of the misspelt
     * name where that is more. A `lettersPerEdit` of 0 allows no share of the length, and
     * `fewest` edits alone.
     *
     * @throws InvalidArgumentException where either is negative
     */
    public static function of(int $fewest, int $lettersPerEdit): self
    {
        return new self(Bounds::count($fewest), Bounds::count($lettersPerEdit));
    }

    /** The fewest edits it allows any name. */
    public function fewest(): int
    {
        return $this->fewest;
    }

    /** How many characters of a name each further edit takes, or 0 where the length allows none. */
    public function lettersPerEdit(): int
    {
        return $this->lettersPerEdit;
    }

    /** How many edits it allows `name`, counted from its characters, as UTF-8 reads them. */
    public function allows(#[SensitiveParameter] string $name): int
    {
        return $this->allowed(\count(Nearest::characters($name)));
    }

    /**
     * How many edits it allows a name of `characters` characters.
     *
     * @internal
     */
    public function allowed(int $characters): int
    {
        $share = $this->lettersPerEdit === 0 ? 0 : intdiv($characters, $this->lettersPerEdit);

        return max($this->fewest, $share);
    }
}
