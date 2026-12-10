<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

use Lunarlight\Ip\Internal\Parser;
use SensitiveParameter;
use Stringable;

/**
 * An IPv4 or IPv6 address, read as the Rust crate `lunarlight-ip` reads one and written as it
 * writes one.
 *
 * IPv4 is four decimal numbers from 0 to 255 with no zero before a digit, since one reader takes
 * `010` as octal and another as decimal. IPv6 is written as RFC 4291 writes it: up to eight groups of
 * up to four hexadecimal digits in either case, one `::` for one or more groups of zeros, and the last
 * two groups as an IPv4 address where the writer chose to. Nothing else is read: no older IPv4 form,
 * no brackets, and no zone, which is refused by a reason of its own, since it names one of this
 * machine's links and means nothing to another.
 *
 * It is written as RFC 5952 recommends, as the crate writes it: lower case, no zero before a digit,
 * the longest run of two or more zero groups (the first of equals) as `::`, and an IPv4-mapped
 * address as `::ffff:` and its IPv4 part in dotted decimal. The address keeps the family it was
 * written in.
 */
final readonly class Address implements Stringable
{
    /** The most bytes of an address: `0000:0000:0000:0000:0000:ffff:255.255.255.255`. */
    public const int MOST_BYTES = 45;

    private function __construct(
        #[SensitiveParameter]
        private string $bytes,
    ) {}

    /**
     * `text`, where it is an address as it is written.
     *
     * @throws IpError where it is empty, longer than {@see Address::MOST_BYTES} (refused before it is
     *                 read), an IPv6 address with a zone, or not an address
     */
    public static function read(
        #[SensitiveParameter]
        string $text,
    ): self {
        if ($text === '') {
            throw new IpError(Reason::Empty);
        }
        if (\strlen($text) > self::MOST_BYTES) {
            throw new IpError(Reason::TooLong);
        }
        $zone = strpos($text, '%');
        if ($zone !== false) {
            throw new IpError(Parser::ipv6Of(substr($text, 0, $zone)) === null ? Reason::Address : Reason::Zone);
        }
        $bytes = Parser::address($text);

        return $bytes === null ? throw new IpError(Reason::Address) : new self($bytes);
    }

    /**
     * The address of these 4 or 16 bytes, in the order a network sends them.
     *
     * @throws IpError where they are neither 4 nor 16
     */
    public static function ofBytes(
        #[SensitiveParameter]
        string $bytes,
    ): self {
        return \in_array(\strlen($bytes), [4, 16], true) ? new self($bytes) : throw new IpError(Reason::Address);
    }

    /** 4 or 6. */
    public function version(): int
    {
        return \strlen($this->bytes) === 4 ? 4 : 6;
    }

    /** Its 4 or 16 bytes, in the order a network sends them. */
    public function bytes(): string
    {
        return $this->bytes;
    }

    /** The IPv4 address an IPv4-mapped one maps, and any other address as it is. */
    public function unmapped(): self
    {
        return $this->mapped() ? new self(substr($this->bytes, 12)) : $this;
    }

    /** The IPv4 address this IPv6 one carries, and the form it carries it in, or null. */
    public function carried(): ?Carried
    {
        return Carried::of($this);
    }

    /**
     * Every block of IANA's registries of special-purpose addresses that holds the address, the
     * widest first.
     *
     * @return list<Special>
     */
    public function special(): array
    {
        return Special::holding($this);
    }

    /** Whether two addresses are the same, in the same family. */
    public function same(self $other): bool
    {
        return $this->bytes === $other->bytes;
    }

    public function __toString(): string
    {
        if (\strlen($this->bytes) === 4) {
            $parts = [];
            foreach (str_split($this->bytes) as $byte) {
                $parts[] = \ord($byte);
            }

            return implode('.', $parts);
        }
        if ($this->mapped()) {
            return '::ffff:' . $this->unmapped();
        }
        /** @var non-empty-list<int> $groups */
        $groups = array_values((array) unpack('n8', $this->bytes));
        $hex = [];
        foreach ($groups as $group) {
            $hex[] = dechex($group);
        }
        [$start, $length] = self::longestZeros($groups);
        if ($length < 2) {
            return implode(':', $hex);
        }

        return implode(':', \array_slice($hex, 0, $start)) . '::' . implode(':', \array_slice($hex, $start + $length));
    }

    /** Whether the address is IPv4-mapped: `::ffff:0:0/96`. */
    private function mapped(): bool
    {
        return \strlen($this->bytes) === 16 && str_starts_with($this->bytes, str_repeat("\0", 10) . "\xff\xff");
    }

    /**
     * Where the longest run of zero groups starts and how long it is, the first of equals: a group
     * that is not zero is a run of none.
     *
     * @param non-empty-list<int> $groups
     *
     * @return array{int, int}
     */
    private static function longestZeros(
        #[SensitiveParameter]
        array $groups,
    ): array {
        // Where the first run of each length that is seen starts.
        $starts = [];
        $current = 0;
        foreach ($groups as $at => $group) {
            $current = $group === 0 ? $current + 1 : 0;
            $starts[$current] ??= $at - $current + 1;
        }
        $length = max(array_keys($starts));

        return [$starts[$length], $length];
    }
}
