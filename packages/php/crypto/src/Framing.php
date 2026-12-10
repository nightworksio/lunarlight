<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/**
 * How each part of a {@see Parts}, the tag first, is written before it is hashed, by the name the
 * Rust crate gives it.
 *
 * Every framing is prefix-free: read from its start, it says where each part ends, so no two lists
 * of parts are the same bytes. A digest that is kept cannot change, so a program names the framing
 * the digests it keeps were taken with; a new use is best served by `BigEndian`, whose length is
 * read with no parser.
 */
enum Framing: string
{
    /** `<length in decimal>:<bytes>,`, with no leading zero. */
    case Netstring = 'netstring';

    /** The length as eight bytes, least significant first, then the bytes. */
    case LittleEndian = 'little_endian';

    /** The length as eight bytes, most significant first, then the bytes. */
    case BigEndian = 'big_endian';

    /** `part` with its length before it, as this framing writes one. */
    public function framed(#[SensitiveParameter] string $part): string
    {
        $length = \strlen($part);

        return match ($this) {
            self::Netstring => "{$length}:{$part},",
            self::LittleEndian => pack('P', $length) . $part,
            self::BigEndian => pack('J', $length) . $part,
        };
    }
}
