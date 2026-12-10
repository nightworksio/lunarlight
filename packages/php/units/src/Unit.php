<?php

declare(strict_types=1);

namespace Lunarlight\Units;

/**
 * A unit of bytes, by its symbol, the one spelling it is written and read in.
 *
 * The exa units are the largest a count of 64 bits reaches; a zetta or a yotta of anything is more
 * than any size here holds, so neither is known.
 */
enum Unit: string
{
    /** One byte. */
    case Byte = 'B';
    /** 1000 bytes. Its `k` is small, as SI writes it. */
    case Kilobyte = 'kB';
    /** 1000² bytes. */
    case Megabyte = 'MB';
    /** 1000³ bytes. */
    case Gigabyte = 'GB';
    /** 1000⁴ bytes. */
    case Terabyte = 'TB';
    /** 1000⁵ bytes. */
    case Petabyte = 'PB';
    /** 1000⁶ bytes. */
    case Exabyte = 'EB';
    /** 1024 bytes. Its `K` is a capital, as IEC writes it. */
    case Kibibyte = 'KiB';
    /** 1024² bytes. */
    case Mebibyte = 'MiB';
    /** 1024³ bytes. */
    case Gibibyte = 'GiB';
    /** 1024⁴ bytes. */
    case Tebibyte = 'TiB';
    /** 1024⁵ bytes. */
    case Pebibyte = 'PiB';
    /** 1024⁶ bytes. */
    case Exbibyte = 'EiB';

    /**
     * How many bytes one of it is.
     *
     * @return positive-int
     */
    public function bytes(): int
    {
        return match ($this) {
            self::Byte => 1,
            self::Kilobyte => 1_000,
            self::Megabyte => 1_000_000,
            self::Gigabyte => 1_000_000_000,
            self::Terabyte => 1_000_000_000_000,
            self::Petabyte => 1_000_000_000_000_000,
            self::Exabyte => 1_000_000_000_000_000_000,
            self::Kibibyte => 1 << 10,
            self::Mebibyte => 1 << 20,
            self::Gibibyte => 1 << 30,
            self::Tebibyte => 1 << 40,
            self::Pebibyte => 1 << 50,
            self::Exbibyte => 1 << 60,
        };
    }
}
