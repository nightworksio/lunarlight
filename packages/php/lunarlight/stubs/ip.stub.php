<?php

// The classes ext-lunarlight registers for `ip`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ip\`. A plain value is a `readonly` property, which the extension serves
// by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ip {
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;

    /** Why a text is not an address or a range, by the name it has in every language. */
    enum Reason: string
    {
        case Empty = 'empty';
        case TooLong = 'too_long';
        case Zone = 'zone';
        case Address = 'address';
        case Prefix = 'prefix';
        case HostBits = 'host_bits';

        /** What the reason means, in the crate's words. */
        public function says(): string
        {
        }
    }

    /**
     * Why a text is not an address or a range: the kind of fault and nothing else. It holds nothing
     * of the text, so it may be printed wherever the text may not. Only the extension makes one.
     */
    final class IpError extends RuntimeException implements Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /** The form an IPv6 address carries an IPv4 one in, by the name it has in every language. */
    enum Form: string
    {
        /**
         * `::ffff:0:0/96`, IPv4-mapped (RFC 4291, section 2.5.5.2): how a socket of both families
         * shows an IPv4 peer.
         */
        case Mapped = 'mapped';

        /** `::/96` but `::` and `::1`, IPv4-compatible (RFC 4291, section 2.5.5.1), deprecated. */
        case Compatible = 'compatible';

        /** `::ffff:0:0:0/96`, IPv4-translated (RFC 2765, section 2.1). */
        case Translated = 'translated';

        /** `64:ff9b::/96`, NAT64's well-known prefix (RFC 6052, section 2.1). */
        case Nat64 = 'nat64';

        /** `2002::/16`, 6to4 (RFC 3056, section 2), the relay's IPv4 address next. */
        case SixToFour = '6to4';

        /** `2001::/32`, Teredo (RFC 4380, section 4): the server's address, and the client's inverted. */
        case Teredo = 'teredo';

        /** An ISATAP interface identifier, `0:5efe` or `200:5efe` and an IPv4 address, under any prefix (RFC 5214). */
        case Isatap = 'isatap';
    }

    /**
     * An IPv4 or IPv6 address, read one way and written one way, as RFC 5952 recommends: lower
     * case, no zero before a digit, the longest run of two or more zero groups (the first of equals)
     * as `::`, and an IPv4-mapped address as `::ffff:` and its IPv4 part in dotted decimal. It keeps
     * the family it was written in.
     *
     * IPv4 is four decimal numbers from 0 to 255 with no zero before a digit, since one reader takes
     * `010` as octal and another as decimal. IPv6 is written as RFC 4291 writes it. Nothing else is
     * read: no older IPv4 form, no brackets, and no zone, which is refused by a reason of its own,
     * since it names one of this machine's links and means nothing to another.
     *
     * Two addresses are never `==`, nor found by `in_array` without its strict flag, whatever they
     * are: an address is equal to itself alone. Whether two are the same is asked of
     * {@see Address::same()}.
     */
    final class Address implements Stringable
    {
        /** The most bytes of an address: `0000:0000:0000:0000:0000:ffff:255.255.255.255`. */
        public const int MOST_BYTES = 45;

        private function __construct()
        {
        }

        /**
         * `text`, where it is an address as it is written.
         *
         * @throws IpError where it is empty, longer than {@see Address::MOST_BYTES} (refused before it
         *                 is read), an IPv6 address with a zone, or no address
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The address of these 4 or 16 bytes, in the order a network sends them.
         *
         * @throws IpError of {@see Reason::Address} where they are neither 4 nor 16
         */
        public static function ofBytes(#[SensitiveParameter] string $bytes): self
        {
        }

        /** 4 or 6. */
        public function version(): int
        {
        }

        /** Its 4 or 16 bytes, in the order a network sends them. */
        public function bytes(): string
        {
        }

        /** The IPv4 address an IPv4-mapped one maps, and any other address as it is. */
        public function unmapped(): self
        {
        }

        /** The IPv4 address this IPv6 one carries, and the form it carries it in, or null. */
        public function carried(): ?Carried
        {
        }

        /**
         * Every block of IANA's registries of special-purpose addresses that holds the address, the
         * widest first, of its own family alone: an IPv4-mapped address is in the IPv4-mapped block.
         *
         * @return list<Special>
         */
        public function special(): array
        {
        }

        /**
         * Whether the address is public: no block of IANA's registries that holds it says it is not
         * globally reachable, and an IPv6 address that carries an IPv4 one carries a public one.
         */
        public function public(): bool
        {
        }

        /** Whether two addresses are the same, in the same family. */
        public function same(Address $other): bool
        {
        }

        public function __toString(): string
        {
        }
    }

    /**
     * The IPv4 address an IPv6 address carries, and the form it carries it in: a connection to such
     * an address ends at the IPv4 one, so whoever judges where one goes judges the IPv4 address too.
     * Only the extension makes one.
     */
    final class Carried
    {
        /** The form. */
        public readonly Form $form;

        /** The IPv4 address a connection ends at: for Teredo, the client's. */
        public readonly Address $ipv4;

        /** The Teredo server's address, for Teredo alone. */
        public readonly ?Address $server;

        private function __construct()
        {
        }
    }

    /**
     * A block of IANA's registries of special-purpose addresses, and what the registry says of the
     * addresses in it. A flag is null where the registry says `N/A`, or nothing, as it does for a
     * block it deprecated. Only the extension makes one.
     */
    final class Special
    {
        /** The block. */
        public readonly Range $range;

        /** Its name in the registry, as IANA writes it, such as `Private-Use`. */
        public readonly string $name;

        /** Whether an address of the block may be the source of a packet. */
        public readonly ?bool $source;

        /** Whether an address of the block may be the destination of a packet. */
        public readonly ?bool $destination;

        /** Whether a router may forward a packet with an address of the block. */
        public readonly ?bool $forwardable;

        /** Whether a packet with an address of the block may be forwarded across the internet. */
        public readonly ?bool $globallyReachable;

        /** Whether the block is set aside by a protocol itself. */
        public readonly ?bool $reservedByProtocol;

        private function __construct()
        {
        }
    }

    /**
     * A range of addresses in CIDR notation, `192.0.2.0/24`.
     *
     * A range is always its first address and its prefix, with no bit set past the prefix, so one
     * range has one spelling. A range written with such a bit, as `10.0.0.1/8`, is refused rather
     * than read as one its writer may not have meant; {@see Range::around()} masks those bits on
     * purpose. An IPv4-mapped address is matched as the IPv4 host it maps, and a client is counted
     * by {@see Range::key()}.
     */
    final class Range implements Stringable
    {
        /** The most bytes of a range: the longest address, a slash and three digits. */
        public const int MOST_BYTES = 49;

        /**
         * The prefix an IPv6 client is counted by: a household or a phone has a whole `/64` at least
         * (RFC 6177, RFC 7934), and picks a new address in it as often as it likes.
         */
        public const int KEY_PREFIX_V6 = 64;

        private function __construct()
        {
        }

        /**
         * `text`, where it is a range: an address and a prefix after a slash, or an address alone,
         * which is the range of that one address.
         *
         * @throws IpError where it is empty, longer than {@see Range::MOST_BYTES}, its address is
         *                 none, its prefix is none of its address, or a bit past the prefix is set
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The range of `prefix` bits that holds `address`: the address with every bit past the prefix
         * cleared. No range of fewer than 96 bits holds an IPv4-mapped address, so such a prefix
         * around one is refused, and a caller that wants the client's neighbours asks around the
         * IPv4 address it maps.
         *
         * @throws IpError of {@see Reason::Prefix} where `prefix` is below 0, longer than the address,
         *                 or shorter than 96 for an IPv4-mapped one
         */
        public static function around(Address $address, int $prefix): self
        {
        }

        /**
         * The range a client at `address` is counted by: an IPv4 address on its own, an IPv6 address
         * by the range of {@see Range::KEY_PREFIX_V6} bits that holds it, and an IPv4-mapped address
         * as the IPv4 host it maps. Its text is the same for every address of the client in every
         * language.
         */
        public static function key(Address $address): self
        {
        }

        /**
         * The ranges whose addresses are not public, in the order of their addresses, IPv4's first,
         * with none a wider one holds: the table {@see Address::public} judges by, for a firewall's
         * rules or a list an application shows. An address is asked of {@see Address::public}, as an
         * IPv6 one that carries an IPv4 one is judged by the IPv4 one, which no range says.
         *
         * @return list<Range>
         */
        public static function notPublic(): array
        {
        }

        /** The first address of the range. */
        public function first(): Address
        {
        }

        /**
         * The last address the range holds: the first with every bit past the prefix set, or, for an
         * IPv6 range of fewer than 96 bits that ends with the IPv4-mapped block, the address before
         * it, `::fffe:ffff:ffff`.
         */
        public function last(): Address
        {
        }

        /** How many leading bits every address of the range shares. */
        public function prefix(): int
        {
        }

        /**
         * Whether `address` is in the range. An IPv4-mapped address is matched as the IPv4 host it
         * maps, and a range within `::ffff:0:0/96` whose prefix reaches into the IPv4 part as the
         * IPv4 range it maps; every other address is in a range of its own family alone.
         */
        public function contains(Address $address): bool
        {
        }

        /** The first address, a slash and the prefix: `192.0.2.0/24`. */
        public function __toString(): string
        {
        }
    }
}
