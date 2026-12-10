<?php

declare(strict_types=1);

namespace Lunarlight\Units;

/** Why a text is not a size, by the name it has in every language. */
enum Reason: string
{
    /** The text holds nothing but white space. */
    case Empty = 'empty';
    /** The text is longer than any size is written in, and was not read. */
    case TooLong = 'too_long';
    /**
     * The number is not digits with at most one point between two of them: no sign, no exponent, no
     * separator of thousands, and no comma for a point, since `1,500` is a thousand and a half in one
     * language and one and a half in another.
     */
    case Number = 'number';
    /** The number has more digits after its point than any unit tells apart by a byte. */
    case Places = 'places';
    /** A count of bytes has a fraction: a byte is not split. */
    case PartialByte = 'partial_byte';
    /** The unit is none this reads. */
    case Unit = 'unit';
    /**
     * The unit is not written as its symbol, and could mean thousands, 1024s or bits: `KB`, `kb`, `Mb`,
     * `kib`, or a bare `K` where the caller has not said what a bare letter means.
     */
    case Ambiguous = 'ambiguous';
    /** The size is more bytes than a signed count of 64 bits holds. */
    case TooLarge = 'too_large';

    /** What the reason says, as the Rust crate says it. */
    public function says(): string
    {
        return match ($this) {
            self::Empty => 'the text holds no size',
            self::TooLong => 'the text is longer than any size is written in',
            self::Number => 'the number is not digits with at most one point between them',
            self::Places => 'the number has more than 18 digits after its point',
            self::PartialByte => 'a count of bytes has no fraction',
            self::Unit => 'the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB',
            self::Ambiguous => 'the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on',
            self::TooLarge => 'the size is more than 9223372036854775807 bytes',
        };
    }
}
