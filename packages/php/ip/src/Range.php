<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

use SensitiveParameter;
use Stringable;

/**
 * A range of addresses in CIDR notation, `192.0.2.0/24`, read and matched as the Rust crate does.
 *
 * A range is always its first address and its prefix, with no bit set past the prefix, so one range
 * has one spelling. A range written with such a bit, as `10.0.0.1/8`, is refused rather than read as
 * one its writer may not have meant; {@see Range::around()} masks those bits on purpose. An
 * IPv4-mapped address is matched as the IPv4 host it maps, and a client is counted by
 * {@see Range::key()}.
 */
final readonly class Range implements Stringable
{
    /** The most bytes of a range: the longest address, a slash and three digits. */
    public const int MOST_BYTES = 49;

    /**
     * The prefix an IPv6 client is counted by: a household or a phone has a whole `/64` at least
     * (RFC 6177, RFC 7934), and picks a new address in it as often as it likes.
     */
    public const int KEY_PREFIX_V6 = 64;

    /** The bits of an IPv6 address before the IPv4 address it maps. */
    private const int MAPPED_BITS = 96;

    private function __construct(
        private Address $first,
        private int $prefix,
    ) {}

    /**
     * `text`, where it is a range: an address and a prefix after a slash, or an address alone, which
     * is the range of that one address.
     *
     * @throws IpError where it is empty, longer than {@see Range::MOST_BYTES}, its address is none,
     *                 its prefix is none of its address, or a bit past the prefix is set
     */
    public static function read(
        #[SensitiveParameter]
        string $text,
    ): self {
        // Address::read refuses an empty text, as empty.
        if (\strlen($text) > self::MOST_BYTES) {
            throw new IpError(Reason::TooLong);
        }
        $slash = strrpos($text, '/');
        if ($slash === false) {
            $address = Address::read($text);

            return new self($address, self::bits($address));
        }
        $address = Address::read(substr($text, 0, $slash));
        $prefix = self::prefixOf(substr($text, $slash + 1), self::bits($address));
        if ($prefix === null) {
            throw new IpError(Reason::Prefix);
        }
        $range = new self(self::masked($address, $prefix), $prefix);

        return $range->first->same($address) ? $range : throw new IpError(Reason::HostBits);
    }

    /**
     * The range of `prefix` bits that holds `address`: the address with every bit past the prefix
     * cleared.
     *
     * An IPv4-mapped address is the IPv4 host it maps, which {@see Range::contains()} matches only by
     * an IPv4 range or one within `::ffff:0:0/96`, so no range of fewer than 96 bits holds it:
     * `::ffff:192.0.2.77` around 64 would be `::/64`, and a ban of it would ban everyone but the
     * client. Such a prefix is refused, and a caller that wants the client's neighbours asks around
     * the IPv4 address it maps.
     *
     * @throws IpError where `prefix` is longer than the address, negative, or shorter than 96 for an
     *                 IPv4-mapped one
     */
    public static function around(Address $address, int $prefix): self
    {
        $mapped = $address->unmapped()->version() !== $address->version();
        if ($prefix < 0 || $prefix > self::bits($address) || ($mapped && $prefix < self::MAPPED_BITS)) {
            throw new IpError(Reason::Prefix);
        }

        return new self(self::masked($address, $prefix), $prefix);
    }

    /**
     * The range a client at `address` is counted by: an IPv4 address on its own, an IPv6 address by
     * the range of {@see Range::KEY_PREFIX_V6} bits that holds it, and an IPv4-mapped address as the
     * IPv4 host it maps. Its text is the same for every address of the client in every language.
     */
    public static function key(Address $address): self
    {
        $address = $address->unmapped();

        return self::around($address, $address->version() === 4 ? 32 : self::KEY_PREFIX_V6);
    }

    /** The first address of the range. */
    public function first(): Address
    {
        return $this->first;
    }

    /**
     * The last address of the range: the first with every bit past the prefix set.
     *
     * An IPv6 range of fewer than 96 bits holds no IPv4-mapped address, as {@see Range::contains()}
     * says, so one that ends with the IPv4-mapped block, from `::/80` to `::fffe:0:0/95`, ends at the
     * address before it, `::fffe:ffff:ffff`: the last it holds.
     */
    public function last(): Address
    {
        $bytes = $this->first->bytes();
        $last = Address::ofBytes($bytes | ~self::mask(\strlen($bytes), $this->prefix));
        $mapped = $last->unmapped()->version() !== $last->version();

        return $mapped && $this->prefix < self::MAPPED_BITS ? Address::read('::fffe:ffff:ffff') : $last;
    }

    /** How many leading bits every address of the range shares. */
    public function prefix(): int
    {
        return $this->prefix;
    }

    /**
     * Whether `address` is in the range. An IPv4-mapped address is matched as the IPv4 host it maps,
     * and a range within `::ffff:0:0/96` whose prefix reaches into the IPv4 part as the IPv4 range it
     * maps; every other address is in a range of its own family alone.
     */
    public function contains(Address $address): bool
    {
        [$first, $prefix] = [$this->first, $this->prefix];
        if ($prefix >= self::MAPPED_BITS && $first->unmapped()->version() !== $first->version()) {
            [$first, $prefix] = [$first->unmapped(), $prefix - self::MAPPED_BITS];
        }
        $address = $address->unmapped()->bytes();
        $first = $first->bytes();
        if (\strlen($address) !== \strlen($first)) {
            return false;
        }
        $mask = self::mask(\strlen($first), $prefix);

        return ($address & $mask) === ($first & $mask);
    }

    /** The first address, a slash and the prefix: `192.0.2.0/24`. */
    public function __toString(): string
    {
        return "{$this->first}/{$this->prefix}";
    }

    private static function bits(Address $address): int
    {
        return \strlen($address->bytes()) * 8;
    }

    /** `address` with every bit past the first `prefix` cleared. */
    private static function masked(Address $address, int $prefix): Address
    {
        return Address::ofBytes($address->bytes() & self::mask(\strlen($address->bytes()), $prefix));
    }

    /** The bytes of a mask of `length` bytes with the leading `prefix` bits set. */
    private static function mask(int $length, int $prefix): string
    {
        $mask = '';
        for ($byte = 0; $byte < $length; $byte++) {
            // A byte wholly past the prefix has a negative count of bits, and a shift of more
            // than 8 leaves none of them set either.
            $left = min(8, $prefix - $byte * 8);
            $mask .= \chr((0xFF << (8 - $left)) & 0xFF);
        }

        return $mask;
    }

    /** `written` as a prefix of at most `most` bits: one to three digits, with no zero before a digit. */
    private static function prefixOf(
        #[SensitiveParameter]
        string $written,
        int $most,
    ): ?int {
        $digits = preg_match('/\A(?:0|[1-9][0-9]{0,2})\z/', $written) === 1;
        $prefix = (int) $written;

        return $digits && $prefix <= $most ? $prefix : null;
    }
}
