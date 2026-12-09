<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Closure;
use SensitiveParameter;

/**
 * The functions every message can use, and the application's own beside them.
 *
 * @internal
 */
final class Builtin
{
    /**
     * What the function of this name answers, the application's asked of `others`.
     *
     * @param Closure(string, Call): (Resolved|string|null) $others the application's functions
     *
     * @return Resolved|string what it resolved to, or the kind of error
     */
    public static function call(string $name, Call $call, Closure $others): Resolved|string
    {
        return match ($name) {
            'string' => self::string($call),
            'number', 'integer', 'offset', 'percent' => Numeric::number($name, $call),
            'icu:list' => self::list($call),
            // How a locale writes a date is data only the extension has.
            'date', 'time', 'datetime' => 'unsupported_operation',
            default => $others($name, $call) ?? 'unknown_function',
        };
    }

    /**
     * A list, as it is written where nothing says how: with commas, which is how it is written
     * without the data of how each locale lists, which only the extension has.
     *
     * @param list<string> $items
     */
    public static function listed(#[SensitiveParameter] array $items): string
    {
        return implode(', ', $items);
    }

    private static function list(Call $call): Resolved|string
    {
        $value = $call->operand?->value;

        return \is_array($value) ? new Resolved($value, self::listed($value)) : 'bad_operand';
    }

    private static function string(Call $call): Resolved|string
    {
        $value = $call->operand?->value;
        if ($value === null || \is_array($value)) {
            return 'bad_operand';
        }
        $text = (string) $value;

        return new Resolved($text, $text, chooses: [Nfc::normal($text)]);
    }
}
