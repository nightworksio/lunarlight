<?php

declare(strict_types=1);

namespace Lunarlight\Units;

/**
 * Which units a size is written in: thousands, as SI counts them, or 1024s, as IEC 80000-13 counts
 * them.
 *
 * The two are kept apart by name. A writer that divides by 1024 and still writes `GB` shows 1.5 GB as
 * 1.4 GB; each unit here has one size and one symbol, so a figure means one count whoever reads it.
 */
enum System: string
{
    /** `kB`, `MB`, `GB`, … in steps of 1000: what a disk, a network and a price list quote. */
    case Decimal = 'decimal';
    /** `KiB`, `MiB`, `GiB`, … in steps of 1024: what memory and a file system's blocks are counted in. */
    case Binary = 'binary';

    /** How many of one unit make the next: 1000 or 1024. */
    public function step(): int
    {
        return match ($this) {
            self::Decimal => 1000,
            self::Binary => 1024,
        };
    }

    /**
     * Its units, smallest first, starting with the byte, which both share.
     *
     * @return non-empty-list<Unit>
     */
    public function units(): array
    {
        return match ($this) {
            self::Decimal => [
                Unit::Byte,
                Unit::Kilobyte,
                Unit::Megabyte,
                Unit::Gigabyte,
                Unit::Terabyte,
                Unit::Petabyte,
                Unit::Exabyte,
            ],
            self::Binary => [
                Unit::Byte,
                Unit::Kibibyte,
                Unit::Mebibyte,
                Unit::Gibibyte,
                Unit::Tebibyte,
                Unit::Pebibyte,
                Unit::Exbibyte,
            ],
        };
    }
}
