<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Lunarlight\MessageFormat\Number;
use ValueError;

/** The functions of the conformance suite, which `vectors/messageformat/README.md` describes. */
final class Tested
{
    /**
     * @param array<string, mixed> $call
     *
     * @return null|string|array<string, mixed>
     */
    public static function call(string $name, array $call): string|array|null
    {
        [$writes, $chooses] = match ($name) {
            'test:function' => [true, true],
            'test:format' => [true, false],
            'test:select' => [false, true],
            default => [null, null],
        };
        $operand = $call['operand'];
        if ($writes === null || $chooses === null) {
            return null;
        }
        if (!\is_array($operand)) {
            return 'bad_operand';
        }
        $value = $operand['value'];
        try {
            $number = $value instanceof Number ? $value : Number::of(\is_string($value) ? $value : '');
        } catch (ValueError) {
            return 'bad_operand';
        }
        $options = array_merge((array) $operand['options'], (array) $call['options']);
        ksort($options);
        $written = (string) $number;
        [$whole, $fraction] = array_pad(explode('.', $written, 2), 2, '0');
        [$text, $keys] = match ($options['decimalPlaces'] ?? '') {
            '', '0' => [$whole, ['1']],
            '1' => ["{$whole}." . $fraction[0], ['1.0', '1']],
            default => [null, []],
        };
        if ($text === null) {
            return 'bad_option';
        }
        $keys = $written === '1' ? $keys : [];
        $errors = [];
        [$writes, $chooses] = match ($options['fails'] ?? '') {
            '', 'never' => [$writes, $chooses],
            'format' => [false, $chooses],
            'select' => [$writes, false],
            'always' => [false, false],
            default => [$writes, $chooses],
        };
        if (!\in_array($options['fails'] ?? '', ['', 'never', 'format', 'select', 'always'], true)) {
            $errors[] = 'bad_option';
        }

        return [
            'value' => $number,
            'options' => $options,
            ...($writes ? ['text' => $text] : ['text_error' => 'bad_option']),
            'chooses' => $chooses ? $keys : null,
            'errors' => $errors,
        ];
    }
}
