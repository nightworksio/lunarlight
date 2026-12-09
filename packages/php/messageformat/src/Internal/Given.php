<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\MessageFormat\Number;
use SensitiveParameter;
use TypeError;
use ValueError;

/**
 * A value as a message is given it: an `int`, a `float` or a `Number` is a number, a string is
 * text, and a list of strings is a list.
 *
 * @internal
 */
final class Given
{
    /**
     * @return string|Decimal|list<string>
     *
     * @throws TypeError|ValueError where it is none of these
     */
    public static function value(#[SensitiveParameter] mixed $value): string|Decimal|array
    {
        if (\is_int($value)) {
            return Decimal::integer($value);
        }
        if (\is_float($value)) {
            return Decimal::float($value)
                ?? throw new ValueError(self::float($value) . ' is not a number a message is given');
        }
        if (\is_string($value) && Utf8::is($value)) {
            return $value;
        }
        if ($value instanceof Number) {
            return $value->own();
        }
        if (\is_array($value)) {
            // Taken in order whatever its keys are, as a list.
            $texts = [];
            foreach ($value as $text) {
                $texts[] = \is_string($text) && Utf8::is($text)
                    ? $text
                    : throw new TypeError('a list of strings was expected');
            }

            return $texts;
        }

        throw new TypeError('a value of a message is an int, a float, a string, a Number or a list of strings');
    }

    /** A float that is no number, as Rust writes it. */
    private static function float(float $value): string
    {
        return is_nan($value) ? 'NaN' : ($value > 0 ? 'inf' : '-inf');
    }
}
