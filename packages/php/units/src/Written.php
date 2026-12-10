<?php

declare(strict_types=1);

namespace Lunarlight\Units;

use InvalidArgumentException;
use Lunarlight\Units\Internal\Exact;
use Override;
use Stringable;

/**
 * A count of bytes rounded into the unit it is written in: the number and the unit.
 *
 * Written as a text it is `1.5 GB`: the number with a point, never a comma, and as many places as
 * asked for, a zero kept, then a space and the unit's symbol. A caller that writes a number the way a
 * language does takes {@see Written::whole()}, {@see Written::fraction()} and {@see Written::unit()}
 * and writes them itself.
 */
final readonly class Written implements Stringable
{
    /** @param int<0, 3> $places */
    private function __construct(private int $scaled, private int $places, private Unit $unit) {}

    /**
     * `bytes` in the largest unit of `system` it fills at least one of, rounded to `places` places
     * ({@see Places::one()} where none is given), the nearest of two equally near being the larger.
     *
     * Bytes are written whole, with no places: `512 B`. Where the number rounds up to a whole next
     * unit, it is written in that unit, so 999,999 bytes are `1.0 MB` and never `1000.0 kB`; the exa
     * units have none above them. Every step is in whole numbers, so no floating point rounds a size
     * another way: a size exactly between two that can be written, such as 1,050,000 bytes to one
     * place, is the larger, `1.1 MB`, as PHP's `round` rounds a half and a person rounds one.
     *
     * @throws InvalidArgumentException where `bytes` is negative
     */
    public static function of(int $bytes, System $system, ?Places $places = null): self
    {
        if ($bytes < 0) {
            throw new InvalidArgumentException("a size is a count of bytes, not {$bytes}");
        }
        $units = $system->units();
        $at = 0;
        $asked = ($places ?? Places::one())->get();
        while (true) {
            $unit = $units[$at];
            $digits = $unit === Unit::Byte ? 0 : $asked;
            $scale = 10 ** $digits;
            $scaled = Exact::rounded($bytes, $scale, $unit->bytes());
            // From bytes up, a number that rounds to `step` or more of a unit is one or more of the
            // next, and is written in that: the largest unit it fills, or the next where it rounds up
            // to a whole one of it.
            if (isset($units[$at + 1]) && $scaled >= $system->step() * $scale) {
                ++$at;
                continue;
            }

            return new self($scaled, $digits, $unit);
        }
    }

    /** The unit it is written in. */
    public function unit(): Unit
    {
        return $this->unit;
    }

    /**
     * How many places it is written with: none for bytes, and as many as asked for in any other unit.
     *
     * @return int<0, 3>
     */
    public function places(): int
    {
        return $this->places;
    }

    /** The number before the point. */
    public function whole(): int
    {
        return intdiv($this->scaled, 10 ** $this->places);
    }

    /** The places after the point, as one number: `5` for `1.5 GB`, and `50` for `1.050 GB`. */
    public function fraction(): int
    {
        return $this->scaled % 10 ** $this->places;
    }

    #[Override]
    public function __toString(): string
    {
        $fraction = $this->places === 0
            ? ''
            : '.' . str_pad((string) $this->fraction(), $this->places, '0', STR_PAD_LEFT);

        return "{$this->whole()}{$fraction} {$this->unit->value}";
    }
}
