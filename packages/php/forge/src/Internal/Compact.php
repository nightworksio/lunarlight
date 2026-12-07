<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Json\Json;
use Lunarlight\Json\Node;
use SensitiveParameter;

/**
 * A value written back as JSON as the Rust crate writes one it read without knowing its shape: no
 * space between its parts, an object's members in the order of their keys' bytes and a key written
 * twice holding its later value, a whole number as it was written, and any other number as the
 * double nearest it, in the fewest digits that read back as it.
 *
 * @internal
 */
final class Compact
{
    /** The magnitude past which a whole number is read as a double: 2^64, and -2^63. */
    private const string MOST_UNSIGNED = '18446744073709551615';

    private const string MOST_NEGATIVE = '9223372036854775808';

    /** @throws \Lunarlight\Forge\ForgeError {@see \Lunarlight\Forge\Kind::Malformed} where a number is too large for a double */
    public static function written(Node $node): string
    {
        return match ($node->kind) {
            'null' => 'null',
            'bool' => $node->said === true ? 'true' : 'false',
            'string' => Json::quoted(Read::textOf($node)),
            'number' => self::number(\is_string($node->said) ? $node->said : ''),
            'array' => '[' . implode(',', array_map(self::written(...), $node->children)) . ']',
            default => self::object($node),
        };
    }

    private static function object(Node $node): string
    {
        $members = [];
        foreach ($node->children as $member) {
            $members[$member->key->name ?? ''] = $member;
        }
        uksort($members, strcmp(...));
        $written = [];
        foreach ($members as $name => $member) {
            $written[] = Json::quoted((string) $name) . ':' . self::written($member);
        }

        return '{' . implode(',', $written) . '}';
    }

    private static function number(#[SensitiveParameter] string $written): string
    {
        if (preg_match('/^(-?)([0-9]+)$/D', $written, $whole) === 1) {
            $most = $whole[1] === '-' ? self::MOST_NEGATIVE : self::MOST_UNSIGNED;
            $fits = \strlen($whole[2]) < \strlen($most) || (\strlen($whole[2]) === \strlen($most) && strcmp($whole[2], $most) <= 0);
            // A negative zero is no integer to the Rust crate: it is the double -0.0.
            if ($fits && $written !== '-0') {
                return $written;
            }
        }

        return self::double((float) $written);
    }

    /**
     * `value` as the Rust crate writes a double: in the fewest digits that read back as it, with a
     * point, or with an exponent where it is less than 10^-5 or at least 10^16, signed either way.
     */
    private static function double(float $value): string
    {
        if (is_infinite($value) || is_nan($value)) {
            throw Read::malformed();
        }
        $sign = $value < 0 || fdiv(1, $value) < 0 ? '-' : '';
        $value = abs($value);
        if ($value === 0.0) {
            return "{$sign}0.0";
        }
        // Seventeen digits read back as any double; the fewest that do are the ones written.
        $scientific = \sprintf('%.16e', $value);
        for ($precision = 15; $precision >= 0; --$precision) {
            $shorter = \sprintf("%.{$precision}e", $value);
            if ((float) $shorter !== $value) {
                break;
            }
            $scientific = $shorter;
        }
        [$mantissa, $exponent] = explode('e', $scientific);
        $digits = str_replace('.', '', $mantissa);
        $length = \strlen($digits);
        // The value is 0.digits × 10^point.
        $point = (int) $exponent + 1;
        $written = match (true) {
            $point >= $length && $point <= 16 => $digits . str_repeat('0', $point - $length) . '.0',
            $point > 0 && $point <= 16 => substr($digits, 0, $point) . '.' . substr($digits, $point),
            $point > -5 && $point <= 0 => '0.' . str_repeat('0', -$point) . $digits,
            $length === 1 => $digits . self::exponent($point - 1),
            default => $digits[0] . '.' . substr($digits, 1) . self::exponent($point - 1),
        };

        return $sign . $written;
    }

    /** The exponent `power`, as the Rust crate writes it: with its sign, `+` too. */
    private static function exponent(int $power): string
    {
        return $power < 0 ? "e{$power}" : "e+{$power}";
    }
}
