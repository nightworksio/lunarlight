<?php

declare(strict_types=1);

namespace Lunarlight\Ip\Internal;

use Closure;
use SensitiveParameter;

/**
 * An address read from its text as the Rust crate reads it, step for step as Rust's own reader of
 * `core::net` takes it, so every text is an address in both or in neither: each step either reads
 * what it asks for or leaves the place where it was.
 *
 * PHP's own `inet_pton` asks the platform's reader, which differs from one system to the next, so
 * it is not asked.
 *
 * @internal
 */
final class Parser
{
    private int $at = 0;

    private function __construct(
        #[SensitiveParameter]
        private readonly string $text,
    ) {}

    /** The 4 or 16 bytes of the address `text` is, as a whole, or null. */
    public static function address(
        #[SensitiveParameter]
        string $text,
    ): ?string {
        $parser = new self($text);
        // Which is asked first makes no difference: no text reads as both, since one that begins
        // with a dotted address is no IPv6 address.
        // @infection-ignore-all equivalent: no text reads as both
        $read = $parser->ipv4() ?? $parser->ipv6();

        return $parser->at === \strlen($text) ? $read : null;
    }

    /** The 16 bytes of the IPv6 address `text` is, as a whole, or null. */
    public static function ipv6Of(
        #[SensitiveParameter]
        string $text,
    ): ?string {
        $parser = new self($text);
        $read = $parser->ipv6();

        return $parser->at === \strlen($text) ? $read : null;
    }

    /**
     * What `step` reads, or null with the place where it was.
     *
     * @template T
     *
     * @param Closure(): ?T $step
     *
     * @return ?T
     */
    private function atomically(Closure $step): mixed
    {
        $at = $this->at;
        $read = $step();
        if ($read === null) {
            $this->at = $at;
        }

        return $read;
    }

    /**
     * The next character, read, or nothing at the end, which no step reads: each that reads past
     * the end leaves the place where it was.
     */
    private function char(): string
    {
        return $this->text[$this->at++] ?? '';
    }

    /**
     * Whether the next character is `char`, which is read where it is.
     *
     * @phpstan-impure
     */
    private function given(
        #[SensitiveParameter]
        string $char,
    ): bool {
        return $this->atomically(fn(): ?bool => $this->char() === $char ? true : null) === true;
    }

    /**
     * What `inner` reads, after `separator` where `index` is not the first.
     *
     * @template T
     *
     * @param Closure(): ?T $inner
     *
     * @return ?T
     */
    private function separated(string $separator, int $index, Closure $inner): mixed
    {
        return $this->atomically(function () use ($separator, $index, $inner): mixed {
            if ($index > 0 && !$this->given($separator)) {
                // Were `inner` asked here, it would read nothing: what follows a number that was
                // read is no digit, or the number would have taken it.
                // @infection-ignore-all equivalent: what follows a number is no digit
                return null;
            }

            return $inner();
        });
    }

    /** The value of a digit of `radix`, 10 or 16, or null. */
    private static function digit(
        #[SensitiveParameter]
        string $char,
        int $radix,
    ): ?int {
        return match (true) {
            $char >= '0' && $char <= '9' => \ord($char) - 0x30,
            $radix === 16 && $char >= 'a' && $char <= 'f' => \ord($char) - 0x57,
            $radix === 16 && $char >= 'A' && $char <= 'F' => \ord($char) - 0x37,
            default => null,
        };
    }

    /**
     * A number of at most `most` digits of `radix` no larger than `largest`, a zero before a digit
     * taken only where `zeros` is.
     */
    private function number(int $radix, int $most, int $largest, bool $zeros): ?int
    {
        return $this->atomically(function () use ($radix, $most, $largest, $zeros): ?int {
            $leading = $this->at < \strlen($this->text) && $this->text[$this->at] === '0';
            $digits = 0;
            $value = 0;
            while (($digit = $this->atomically(fn(): ?int => self::digit($this->char(), $radix))) !== null) {
                $value = $value * $radix + $digit;
                $digits++;
                if ($digits > $most) {
                    return null;
                }
            }
            if ($digits === 0 || (!$zeros && $leading && $digits > 1)) {
                return null;
            }

            return $value <= $largest ? $value : null;
        });
    }

    /** The four bytes of an IPv4 address in dotted decimal, or null. */
    private function ipv4(): ?string
    {
        return $this->atomically(function (): ?string {
            $bytes = '';
            for ($index = 0; $index < 4; $index++) {
                $part = $this->separated('.', $index, fn(): ?int => $this->number(
                    10,
                    // Four digits with no zero before them are more than 255 in any case.
                    /* @infection-ignore-all equivalent: four digits are above 255 */
                    3,
                    0xFF,
                    false,
                ));
                if ($part === null) {
                    return null;
                }
                $bytes .= \chr($part);
            }

            return $bytes;
        });
    }

    /**
     * Up to `limit` groups parted by `:`, the last two of which may be an IPv4 address, with how
     * many were read and whether the IPv4 address was.
     *
     * @return array{list<int>, bool}
     */
    private function groups(int $limit): array
    {
        $groups = [];
        for ($index = 0; $index < $limit; $index++) {
            if ($index < $limit - 1) {
                $ipv4 = $this->separated(':', $index, fn(): ?string => $this->ipv4());
                if ($ipv4 !== null) {
                    $groups[] = (\ord($ipv4[0]) << 8) | \ord($ipv4[1]);
                    $groups[] = (\ord($ipv4[2]) << 8) | \ord($ipv4[3]);

                    return [$groups, true];
                }
            }
            $group = $this->separated(':', $index, fn(): ?int => $this->number(
                16,
                4,
                // Four hexadecimal digits are never more than 0xFFFF in any case.
                /* @infection-ignore-all equivalent: four digits are at most 0xFFFF */
                0xFFFF,
                true,
            ));
            if ($group === null) {
                break;
            }
            $groups[] = $group;
        }

        return [$groups, false];
    }

    /** The sixteen bytes of an IPv6 address as RFC 4291 writes it, or null. */
    private function ipv6(): ?string
    {
        return $this->atomically(function (): ?string {
            [$head, $ipv4] = $this->groups(8);
            if (\count($head) === 8) {
                return pack('n8', ...$head);
            }
            if ($ipv4 || !$this->given(':') || !$this->given(':')) {
                return null;
            }
            // The `::` stands for at least one group of zeros.
            [$tail] = $this->groups(8 - (\count($head) + 1));
            $zeros = str_repeat("\0\0", 8 - \count($head) - \count($tail));

            return pack('n*', ...$head) . $zeros . pack('n*', ...$tail);
        });
    }
}
