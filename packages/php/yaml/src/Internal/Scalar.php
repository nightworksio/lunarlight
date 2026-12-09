<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Reason;
use Lunarlight\Yaml\Style;
use SensitiveParameter;

/**
 * What a plain scalar is, by the core schema of YAML 1.2.
 *
 * A scalar written without quotes is a null, a boolean, an integer or a float where it is spelled
 * as the core schema spells one, and text otherwise. The spellings are few and exact, and they are
 * all there are: `yes`, `no`, `on`, `off`, `y` and `n` are text, as are `1_000`, `1:30`,
 * `2001-12-14` and `-0x1f`, whatever YAML 1.1 made of them.
 *
 * @internal
 */
final class Scalar
{
    private const array WORDS = [
        '' => ['null', null], '~' => ['null', null], 'null' => ['null', null], 'Null' => ['null', null],
        'NULL' => ['null', null], 'true' => ['bool', true], 'True' => ['bool', true], 'TRUE' => ['bool', true],
        'false' => ['bool', false], 'False' => ['bool', false], 'FALSE' => ['bool', false],
        '.nan' => ['float', NAN], '.NaN' => ['float', NAN], '.NAN' => ['float', NAN],
    ];

    /** The most an integer of 64 bits is, and the least without its sign, as decimal digits. */
    private const string MOST = '9223372036854775807';

    private const string LEAST = '9223372036854775808';

    /** A float, as the core schema writes one, without its sign. */
    private const string FLOAT = '/^(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][-+]?[0-9]+)?$/D';

    /**
     * What the scalar `text` written in `style` is: by the core schema where it is written plainly,
     * and text otherwise.
     *
     * A decimal integer is every digit of it: `017` is seventeen, and `0o17` fifteen. A float is
     * the double nearest to what is written, so `1e999` is infinity, as it is to every reader of
     * doubles. An integer 64 bits do not hold is {@see Reason::Overflow}.
     *
     * @return array{'null'|'bool'|'integer'|'float'|'string', bool|int|float|string|null}|Reason
     */
    public static function held(#[SensitiveParameter] string $text, Style $style): array|Reason
    {
        if ($style !== Style::Plain) {
            return ['string', $text];
        }

        return self::WORDS[$text] ?? self::number($text);
    }

    /**
     * What `text` is where it is no word of the schema: a number, or text.
     *
     * @return array{'integer'|'float'|'string', int|float|string}|Reason
     */
    private static function number(#[SensitiveParameter] string $text): array|Reason
    {
        // The two bases the schema adds take no sign.
        if (preg_match('/^0o([0-7]+)$/D', $text, $octal) === 1) {
            // Twenty-one octal digits are 63 bits.
            $digits = ltrim($octal[1], '0');

            return \strlen($digits) <= 21 ? ['integer', (int) octdec($digits)] : Reason::Overflow;
        }
        if (preg_match('/^0x([0-9a-fA-F]+)$/D', $text, $hex) === 1) {
            $digits = ltrim($hex[1], '0');
            $fits = \strlen($digits) < 16 || (\strlen($digits) === 16 && strpbrk($digits[0], '01234567') !== false);

            return $fits ? ['integer', (int) hexdec($digits)] : Reason::Overflow;
        }
        $negative = str_starts_with($text, '-');
        $unsigned = $negative || str_starts_with($text, '+') ? substr($text, 1) : $text;
        if (\in_array($unsigned, ['.inf', '.Inf', '.INF'], true)) {
            return ['float', $negative ? -INF : INF];
        }
        if ($unsigned !== '' && ctype_digit($unsigned)) {
            $digits = ltrim($unsigned, '0');
            $bound = $negative ? self::LEAST : self::MOST;
            $fits = \strlen($digits) < 19 || (\strlen($digits) === 19 && strcmp($digits, $bound) <= 0);

            return $fits ? ['integer', (int) $text] : Reason::Overflow;
        }
        if (preg_match(self::FLOAT, $unsigned) === 1) {
            return ['float', (float) $text];
        }

        return ['string', $text];
    }
}
