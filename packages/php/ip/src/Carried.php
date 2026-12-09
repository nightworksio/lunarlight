<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

/**
 * The IPv4 address an IPv6 address carries, and the form it carries it in, read as the Rust crate
 * reads it: a connection to such an address ends at the IPv4 one, so whoever judges where one goes
 * judges the IPv4 address too.
 *
 * The forms of a prefix are asked before ISATAP, whose identifier may sit under any of them, and an
 * ISATAP address is read by its last 64 bits alone, since its prefix is a site's own.
 */
final readonly class Carried
{
    private function __construct(
        /** The form. */
        public Form $form,
        /** The IPv4 address a connection ends at: for Teredo, the client's. */
        public Address $ipv4,
        /** The Teredo server's address, for Teredo alone. */
        public ?Address $server,
    ) {}

    /** The IPv4 address `address` carries, and its form, or null where it carries none. */
    public static function of(Address $address): ?self
    {
        $bytes = $address->bytes();
        if (\strlen($bytes) !== 16) {
            return null;
        }
        /** @var list<int> $s */
        $s = array_values((array) unpack('n8', $bytes));
        $last = Address::ofBytes(substr($bytes, 12));
        $zeros = static fn(int $from, int $to): bool => array_sum(\array_slice($s, $from, $to - $from)) === 0;
        $form = match (true) {
            $zeros(0, 5) && $s[5] === 0xFFFF => Form::Mapped,
            $zeros(0, 7) && $s[7] <= 1 => null,
            $zeros(0, 6) => Form::Compatible,
            $zeros(0, 4) && $s[4] === 0xFFFF && $s[5] === 0 => Form::Translated,
            $s[0] === 0x64 && $s[1] === 0xFF9B && $zeros(2, 6) => Form::Nat64,
            $s[0] === 0x2002 => Form::SixToFour,
            $s[0] === 0x2001 && $s[1] === 0 => Form::Teredo,
            \in_array($s[4], [0, 0x200], true) && $s[5] === 0x5EFE => Form::Isatap,
            default => null,
        };

        return match ($form) {
            null => null,
            Form::SixToFour => new self($form, Address::ofBytes(substr($bytes, 2, 4)), null),
            Form::Teredo => new self(
                $form,
                Address::ofBytes(~substr($bytes, 12)),
                Address::ofBytes(substr($bytes, 4, 4)),
            ),
            default => new self($form, $last, null),
        };
    }
}
