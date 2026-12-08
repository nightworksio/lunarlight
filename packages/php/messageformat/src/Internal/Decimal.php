<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A number exactly as it was given, so that 1.0 is not 1: its digits, where they are, and how
 * many zeros are written before and after them. It rounds and is written as the decimals of
 * ICU4X are, which the Rust engine uses, so that each language writes the same digits.
 *
 * Positions are powers of ten: 0 is the ones, -1 the tenths.
 *
 * @internal
 */
final class Decimal
{
    /**
     * How many digits may be before the decimal point, and how many after it, when the number
     * is written without an exponent. Every float is within it.
     */
    public const int DIGITS = 400;

    public const int HALF_EXPAND = 0;

    public const int HALF_TRUNC = 1;

    public const int HALF_EVEN = 2;

    public const int EXPAND = 3;

    public const int TRUNC = 4;

    public const int CEIL = 5;

    public const int FLOOR = 6;

    public const int HALF_CEIL = 7;

    public const int HALF_FLOOR = 8;

    /** A position no number reaches: the bound of ICU4X's, which a number never comes near. */
    private const int MOST = 32767;

    /** @var list<int> the digits, the first the most significant, without zeros at either end */
    private array $digits = [];

    /** The position of the first digit. */
    private int $magnitude = 0;

    /** The position of the first digit that is written, which may be a zero. */
    private int $upper = 0;

    /** The position of the last digit that is written, which may be a zero. */
    private int $lower = 0;

    /** `-` or `+` where one is written. */
    public string $sign = '';

    /**
     * A number as MF2 writes it, such as `-1.5` or `1e6`, and not `01`, `.5` or `+1`. Nothing
     * for another text, and for a number with too many digits.
     */
    public static function number(#[SensitiveParameter] string $text): ?self
    {
        if (!self::isNumber($text)) {
            return null;
        }
        $number = self::read(str_replace('+', '', $text));
        if ($number === null) {
            return null;
        }
        // `0.42e1` is 4.2, and not 04.2.
        $number->upper = max($number->magnitude, 0);
        if ($number->lower < -self::DIGITS || $number->upper >= self::DIGITS) {
            return null;
        }

        return $number;
    }

    /** Whether `text` is a number as MF2 writes it. */
    public static function isNumber(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][-+]?[0-9]+)?$/D', $text) === 1;
    }

    public static function integer(int $number): self
    {
        return self::read((string) $number) ?? new self();
    }

    /**
     * The shortest number that is `number`, as Rust writes a float: without an exponent, and
     * `-0` for the zero below zero. Nothing for infinity and what is no number.
     */
    public static function float(float $number): ?self
    {
        if (!is_finite($number)) {
            return null;
        }
        // The fewest digits that are read back as the float, which are the digits nearest to it.
        $written = \sprintf('%.16e', $number);
        for ($precision = 0; $precision < 16; ++$precision) {
            $shorter = \sprintf("%.{$precision}e", $number);
            if ((float) $shorter === $number) {
                $written = $shorter;
                break;
            }
        }
        [$mantissa, $exponent] = explode('e', $written);
        // PHP writes the zero below zero without its sign, which only its reciprocal has.
        $negative = $number < 0 || fdiv(1, $number) < 0;
        $digits = rtrim(str_replace(['-', '.'], '', $mantissa), '0');
        $point = (int) $exponent + 1;
        if ($digits === '') {
            $plain = '0';
        } elseif ($point <= 0) {
            $plain = '0.' . str_repeat('0', -$point) . $digits;
        } elseif ($point >= \strlen($digits)) {
            $plain = $digits . str_repeat('0', $point - \strlen($digits));
        } else {
            $plain = substr($digits, 0, $point) . '.' . substr($digits, $point);
        }

        return self::number(($negative ? '-' : '') . $plain);
    }

    /**
     * A number as ICU4X reads one, with a sign, a point and an exponent, and with every zero
     * that is written.
     */
    private static function read(#[SensitiveParameter] string $text): ?self
    {
        $number = new self();
        if (str_starts_with($text, '-')) {
            $number->sign = '-';
            $text = substr($text, 1);
        }
        $e = strcspn($text, 'eE');
        $written = substr($text, 0, $e);
        $exponent = $e < \strlen($text) ? substr($text, $e + 1) : null;
        $point = strpos($written, '.');
        $point = $point === false ? \strlen($written) : $point;
        $whole = substr($written, 0, $point);
        $fraction = substr($written, $point + 1);
        if (\strlen($whole) > self::MOST + 1 || \strlen($fraction) > self::MOST + 1) {
            return null;
        }
        $number->upper = max(\strlen($whole) - 1, 0);
        $number->lower = -\strlen($fraction);
        $all = $whole . $fraction;
        $first = strspn($all, '0');
        if ($first === \strlen($all)) {
            return $exponent === null ? $number : null;
        }
        $number->digits = array_map(\intval(...), str_split(rtrim(substr($all, $first), '0')));
        $number->magnitude = \strlen($whole) - 1 - $first;
        if ($exponent !== null) {
            $power = (int) $exponent;
            if (abs($power) > self::MOST) {
                return null;
            }
            $number->multiplyPow10($power);
            if ($number->magnitude > 0) {
                $number->upper = $number->magnitude;
            }
            $end = $number->end();
            if ($end < 0) {
                $number->lower = $end;
            }
        }

        return $number;
    }

    public function isZero(): bool
    {
        return $this->digits === [];
    }

    /** The position of the first digit that is not zero, and 0 for zero. */
    public function start(): int
    {
        return $this->magnitude;
    }

    /** The position of the last digit that is not zero, and 0 for zero. */
    public function end(): int
    {
        return $this->digits === [] ? 0 : $this->magnitude - \count($this->digits) + 1;
    }

    public function multiplyPow10(int $delta): void
    {
        if ($this->upper + $delta > self::MOST || $this->lower + $delta < -self::MOST - 1) {
            // Past what ICU4X holds, the number is zero.
            [$this->digits, $this->magnitude, $this->upper, $this->lower] = [[], 0, 0, 0];

            return;
        }
        if ($delta > 0) {
            $this->upper += $delta;
            $this->lower = min(0, $this->lower + $delta);
        } elseif ($delta < 0) {
            $this->lower += $delta;
            $this->upper = max(0, $this->upper + $delta);
        }
        if ($this->digits !== []) {
            $this->magnitude += $delta;
        }
    }

    /** Leaves out the zeros before the digits. */
    public function trimStart(): void
    {
        $this->upper = max($this->magnitude, 0);
    }

    /** Leaves out the zeros after the digits. */
    public function trimEnd(): void
    {
        $this->lower = min(0, $this->end());
    }

    /** Leaves out the zeros after the point of a whole number. */
    public function trimEndIfInteger(): void
    {
        if ($this->end() >= 0) {
            $this->lower = 0;
        }
    }

    /** Writes zeros before the digits up to the one before `position`. */
    public function padStart(int $position): void
    {
        if ($position > 0) {
            $this->upper = max($position - 1, $this->magnitude);
        }
    }

    /** Writes zeros after the digits down to `position`. */
    public function padEnd(int $position): void
    {
        if ($position <= 0) {
            $this->lower = min($position, $this->end());
        }
    }

    /** The number without the zeros that change nothing. */
    public function shortest(): string
    {
        $number = clone $this;
        $number->trimEnd();

        return (string) $number;
    }

    /** The whole number nearest to this one. A half is rounded away from zero. */
    public function rounded(): self
    {
        $number = clone $this;
        $number->round(0, self::HALF_EXPAND, 1);

        return $number;
    }

    /**
     * This number and `other`, when it has no more digits than can be added: those of a
     * 128-bit integer, which the Rust engine adds them as.
     */
    public function plus(int $other): ?self
    {
        $written = (string) $this;
        $point = strpos($written, '.');
        $power = $point === false ? 0 : \strlen($written) - $point - 1;
        // The other number is shifted by a power of ten, which a 128-bit integer holds to 10^38.
        if ($power > 38) {
            return null;
        }
        $other = $other === 0 ? '0' : $other . str_repeat('0', $power);
        $sum = Digits::sum(str_replace('.', '', $written), $other);
        if ($sum === null) {
            return null;
        }
        $number = self::read($sum) ?? new self();
        $number->multiplyPow10(-$power);

        return $number;
    }

    /** Rounds to `position`, by `mode`, to a multiple of `increment`: 1, 2, 5 or 25. */
    public function round(int $position, int $mode, int $increment): void
    {
        $negative = $this->sign === '-';
        $mode = match ($mode) {
            self::CEIL => $negative ? self::TRUNC : self::EXPAND,
            self::FLOOR => $negative ? self::EXPAND : self::TRUNC,
            self::HALF_CEIL => $negative ? self::HALF_TRUNC : self::HALF_EXPAND,
            self::HALF_FLOOR => $negative ? self::HALF_EXPAND : self::HALF_TRUNC,
            default => $mode,
        };
        $expand = match ($mode) {
            self::EXPAND => true,
            self::TRUNC => false,
            self::HALF_EXPAND => $this->half($position, $increment) !== -1,
            self::HALF_TRUNC => $this->half($position, $increment) === 1,
            default => $this->half($position, $increment) === 1
                || ($this->half($position, $increment) === 0 && $this->even($position, $increment)),
        };
        if ($expand) {
            $this->expand($position, $increment);
        } else {
            $this->trunc($position, $increment);
        }
    }

    /** Whether a number exactly half way rounds away from zero to keep the result even. */
    private function even(int $position, int $increment): bool
    {
        $digit = $this->digit($position);
        $both = $this->digit($position + 1) * 10 + $digit;

        return match ($increment) {
            1 => ($digit & 1) === 1,
            // The multiples in the even places of the range: 0, 4, 8, 12 and so on.
            2 => (($both >> 1) & 1) === 1,
            // 7.5 goes to 10, and 2.5 to 0.
            5 => $digit === 7,
            // 37.5 goes to 50 and 87.5 to 100, and 12.5 to 0 and 62.5 to 50.
            default => $both === 37 || $both === 87,
        };
    }

    /** The digit at `position`. */
    private function digit(int $position): int
    {
        return $position > $this->magnitude ? 0 : $this->digits[$this->magnitude - $position] ?? 0;
    }

    /** Whether what is after the digit at `position` is below half of 1 there (-1), half (0) or above it (1). */
    private function halfAtNext(int $position): int
    {
        $next = $this->digit($position - 1);
        if ($next !== 5) {
            return $next <=> 5;
        }

        return $position - 1 <=> $this->end();
    }

    /**
     * Whether the number is below half an increment past its multiple at `position` (-1), at it (0)
     * or above it (1).
     */
    private function half(int $position, int $increment): int
    {
        $digit = $this->digit($position);
        switch ($increment) {
            case 1:
                return $this->halfAtNext($position);
            case 2:
                return ($digit & 1) === 1 ? $position <=> $this->end() : -1;
            case 5:
                $compared = $digit % 5 <=> 2;

                return $compared === 0 ? $this->halfAtNext($position) : $compared;
            default:
                $compared = ($this->digit($position + 1) * 10 + $digit) % 25 <=> 12;

                return $compared === 0 ? $this->halfAtNext($position) : $compared;
        }
    }

    /** Whether the number is a multiple of the increment at `position` already. */
    private function isRounded(int $position, int $increment): bool
    {
        if ($this->digits === []) {
            return true;
        }
        $end = $this->end();
        if ($increment === 1) {
            return $position <= $end;
        }
        if ($position > $end) {
            return false;
        }
        if ($increment === 25) {
            if ($position < $end) {
                return $position + 1 < $end || $this->digit($position + 1) === 5;
            }

            return \in_array($this->digit($position + 1) * 10 + $this->digit($position), [25, 75], true);
        }

        return $position < $end
            || ($increment === 2 ? ($this->digit($position) & 1) === 0 : $this->digit($position) === 5);
    }

    /** Rounds away from zero. */
    private function expand(int $position, int $increment): void
    {
        $this->lower = min($position, 0);
        $this->upper = max($this->upper, $position - 1);
        if ($this->isRounded($position, $increment)) {
            return;
        }
        if ($position > $this->magnitude) {
            // The position is above the first digit: the number is the increment there.
            $this->digits = $increment === 25 ? [2, 5] : [$increment];
            $this->magnitude = $increment === 25 ? $position + 1 : $position;
            $this->upper = max($this->upper, $this->magnitude);

            return;
        }
        $kept = $this->magnitude - $position + 1;
        $digits = \array_slice(array_pad($this->digits, $kept, 0), 0, $kept);
        $last = $kept - 1;
        switch ($increment) {
            case 2:
                $digits[$last] = ($digits[$last] + 2) & 0xFE;
                break;
            case 5:
                $digits[$last] = $digits[$last] < 5 ? 5 : 10;
                break;
            case 25:
                if ($kept === 1) {
                    $this->digits = [2, 5];
                    ++$this->magnitude;
                    $this->upper = max($this->upper, $this->magnitude);

                    return;
                }
                $both = $digits[$last - 1] * 10 + $digits[$last];
                if ($both < 75) {
                    [$digits[$last - 1], $digits[$last]] = match (true) {
                        $both < 25 => [2, 5],
                        $both < 50 => [5, 0],
                        default => [7, 5],
                    };
                    $this->digits = self::trimmed($digits);

                    return;
                }
                [$digits[$last - 1], $digits[$last]] = [10, 0];
                --$last;
                break;
            default:
                ++$digits[$last];
                break;
        }
        // The digit that was raised carries into those before it, as 199 + 1 is 200.
        $at = $last;
        for (; $at >= 0 && $digits[$at] >= 10; --$at) {
            $digits[$at] = 0;
            if ($at > 0) {
                ++$digits[$at - 1];
            }
        }
        if ($at < 0) {
            $this->digits = [1];
            ++$this->magnitude;
            $this->upper = max($this->upper, $this->magnitude);

            return;
        }
        $this->digits = self::trimmed($digits);
    }

    /** Rounds toward zero. */
    private function trunc(int $position, int $increment): void
    {
        $this->lower = min($position, 0);
        $this->upper = max($this->upper, $position - 1);
        if ($this->isRounded($position, $increment)) {
            return;
        }
        if ($position > $this->magnitude) {
            $this->digits = [];
            $this->magnitude = 0;

            return;
        }
        $kept = $this->magnitude - $position + 1;
        $digits = \array_slice(array_pad($this->digits, $kept, 0), 0, $kept);
        $last = $kept - 1;
        if ($increment === 2) {
            $digits[$last] &= 0xFE;
        } elseif ($increment === 5) {
            $digits[$last] = $digits[$last] < 5 ? 0 : 5;
        } elseif ($increment === 25) {
            if ($kept === 1) {
                $digits[$last] = 0;
            } else {
                $both = $digits[$last - 1] * 10 + $digits[$last];
                [$digits[$last - 1], $digits[$last]] = match (true) {
                    $both < 25 => [0, 0],
                    $both < 50 => [2, 5],
                    $both < 75 => [5, 0],
                    default => [7, 5],
                };
            }
        }
        $this->digits = self::trimmed($digits);
        if ($this->digits === []) {
            $this->magnitude = 0;
        }
    }

    /**
     * The digits without the zeros at their end.
     *
     * @param array<int, int> $digits
     *
     * @return list<int>
     */
    private static function trimmed(#[SensitiveParameter] array $digits): array
    {
        $digits = array_values($digits);
        while ($digits !== [] && $digits[\count($digits) - 1] === 0) {
            array_pop($digits);
        }

        return $digits;
    }

    /** Shows the sign as `display` asks: `auto`, `always`, `exceptZero`, `negative` or `never`. */
    public function signDisplay(#[SensitiveParameter] string $display): void
    {
        $negative = $this->sign === '-';
        $this->sign = match ($display) {
            'always' => $negative ? '-' : '+',
            'never' => '',
            'exceptZero' => $this->digits === [] ? '' : ($negative ? '-' : '+'),
            'negative' => $negative && $this->digits !== [] ? '-' : '',
            default => $negative ? '-' : '',
        };
    }

    /** The number as ICU4X writes it, with each zero that is written, and a point before the tenths. */
    public function __toString(): string
    {
        $written = $this->sign;
        for ($position = $this->upper; $position >= $this->lower; --$position) {
            $written .= ($position === -1 ? '.' : '') . $this->digit($position);
        }

        return $written;
    }
}
