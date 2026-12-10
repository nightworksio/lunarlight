<?php

declare(strict_types=1);

namespace Lunarlight\Units;

/**
 * What a bare letter, `K`, `M`, `G`, `T`, `P` or `E` in either case, means where a size is written
 * with one.
 *
 * A download client writes `10G` for 1024³ bytes and a disk tool for 1000³, and nothing in the letter
 * says which. So a bare letter is refused unless the caller names what the program it reads from
 * means by one.
 */
enum Bare: string
{
    /** A bare letter is refused as {@see Reason::Ambiguous}. */
    case Refused = 'refused';
    /** A bare letter is the decimal unit: `G` is `GB`. */
    case Decimal = 'decimal';
    /** A bare letter is the binary unit: `G` is `GiB`. */
    case Binary = 'binary';

    /** The system a bare letter is read in, or null where one is refused. */
    public function system(): ?System
    {
        return match ($this) {
            self::Refused => null,
            self::Decimal => System::Decimal,
            self::Binary => System::Binary,
        };
    }
}
