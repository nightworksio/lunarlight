<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

use SensitiveParameter;
use Stringable;

/**
 * A CBOR integer: from −2⁶⁴ to 2⁶⁴ − 1, as major types 0 and 1 write them, which no PHP int holds
 * whole. It is held as major type 1 holds it, a sign and a magnitude, and is an int where one holds
 * it, as every label and algorithm of COSE is.
 */
final readonly class Integer implements Stringable
{
    /** Each limb of a decimal, the most a limb holds plus one. */
    private const int LIMB = 1_000_000_000;

    /** @internal */
    public function __construct(
        private bool $negative,
        /** The magnitude as eight bytes, big-endian: the integer itself, or −1 − the integer. */
        #[SensitiveParameter]
        private string $magnitude,
    ) {}

    /** Whether it is below zero. */
    public function isNegative(): bool
    {
        return $this->negative;
    }

    /** The integer, where an int holds it. */
    public function toInt(): ?int
    {
        /** @var array{1: int} $unpacked */
        $unpacked = unpack('J', $this->magnitude);
        $magnitude = $unpacked[1];
        if ($magnitude < 0) {
            return null;
        }

        return $this->negative ? -1 - $magnitude : $magnitude;
    }

    /** The integer in decimal, with a `-` before one below zero. */
    public function __toString(): string
    {
        // The limbs, least first, of the magnitude, and then of one more for a negative integer,
        // which is −1 − its magnitude.
        $limbs = [0];
        foreach (str_split($this->magnitude) as $byte) {
            $limbs = self::grown($limbs, 256, \ord($byte));
        }
        $limbs = array_reverse(self::grown($limbs, 1, $this->negative ? 1 : 0));
        $written = (string) array_shift($limbs);
        foreach ($limbs as $limb) {
            $written .= str_pad((string) $limb, 9, '0', STR_PAD_LEFT);
        }

        return ($this->negative ? '-' : '') . $written;
    }

    /**
     * `limbs` times `times`, plus `carry`, each limb below {@see self::LIMB}.
     *
     * @param non-empty-list<int> $limbs
     *
     * @return non-empty-list<int>
     */
    private static function grown(#[SensitiveParameter] array $limbs, int $times, int $carry): array
    {
        foreach ($limbs as $at => $limb) {
            $sum = $limb * $times + $carry;
            $limbs[$at] = $sum % self::LIMB;
            $carry = intdiv($sum, self::LIMB);
        }
        if ($carry > 0) {
            $limbs[] = $carry;
        }

        return $limbs;
    }
}
