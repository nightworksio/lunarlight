<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

/** Why a text is not an address or a range, by the name it has in every language. */
enum Reason: string
{
    /** The text is empty. */
    case Empty = 'empty';
    /** The text is longer than any address or range is written in, and was not read. */
    case TooLong = 'too_long';
    /** The text is an IPv6 address followed by a zone, as in `fe80::1%eth0`, which means nothing off this machine. */
    case Zone = 'zone';
    /** The text is not an address as one is written: a dotted quad, or IPv6 as RFC 4291 writes it, without brackets. */
    case Address = 'address';
    /**
     * The prefix is not a whole number from 0 to the address's length in bits, with no zero before a
     * digit, or, around an IPv4-mapped address, is shorter than the 96 bits before the IPv4 host it
     * maps, which no shorter range holds.
     */
    case Prefix = 'prefix';
    /** The range has a bit set past its prefix, as `10.0.0.1/8` has. */
    case HostBits = 'host_bits';

    /** What the reason says, as the Rust crate says it. */
    public function says(): string
    {
        return match ($this) {
            self::Empty => 'the text is empty',
            self::TooLong => 'the text is longer than any address or range is written in',
            self::Zone => 'the address names a zone, which means nothing off this machine',
            self::Address => 'the text is not an IPv4 or IPv6 address as one is written',
            self::Prefix => "the prefix is not a whole number from 0 to the address's bits, "
                . 'or from 96 for an IPv4-mapped one',
            self::HostBits => 'the range has a bit set past its prefix',
        };
    }
}
