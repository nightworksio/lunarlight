<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Json\Json;
use SensitiveParameter;

/**
 * A body written as JSON, as the Rust crate writes one: its members in the order of their keys'
 * bytes, with no space between them, and each text as `Json::quoted` writes it.
 *
 * @internal
 */
final class Written
{
    /** @param array<string, string|int|bool|list<string>|list<int>> $members */
    public static function object(#[SensitiveParameter] array $members): string
    {
        ksort($members, SORT_STRING);
        $written = [];
        foreach ($members as $name => $value) {
            $written[] = Json::quoted((string) $name) . ':' . self::value($value);
        }

        return '{' . implode(',', $written) . '}';
    }

    /** @param string|int|bool|list<string>|list<int> $value */
    private static function value(#[SensitiveParameter] string|int|bool|array $value): string
    {
        return match (true) {
            \is_string($value) => Json::quoted($value),
            \is_bool($value) => $value ? 'true' : 'false',
            \is_int($value) => (string) $value,
            default => '[' . implode(',', Lists::map(self::value(...), $value)) . ']',
        };
    }
}
