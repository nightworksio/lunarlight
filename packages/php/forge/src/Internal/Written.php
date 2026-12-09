<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Json\Json;
use SensitiveParameter;

/**
 * A body written as JSON, as the Rust crate writes one: each object's members in the order of their
 * keys' bytes, with no space between them, and each text as `Json::quoted` writes it.
 *
 * A value is a text, a number, a bool, `null`, a list of values, or an object of values by their
 * names, which an array with a key that is no index is.
 *
 * @phpstan-type Value string|int|bool|null|array<array-key, mixed>
 *
 * @internal
 */
final class Written
{
    /** @param array<string, mixed> $members */
    public static function object(#[SensitiveParameter] array $members): string
    {
        ksort($members, SORT_STRING);
        $written = [];
        foreach ($members as $name => $value) {
            $written[] = Json::quoted((string) $name) . ':' . self::value($value);
        }

        return '{' . implode(',', $written) . '}';
    }

    private static function value(#[SensitiveParameter] mixed $value): string
    {
        return match (true) {
            \is_string($value) => Json::quoted($value),
            \is_bool($value) => $value ? 'true' : 'false',
            \is_int($value) => (string) $value,
            \is_array($value) && array_is_list($value) && $value !== [] => '[' . implode(
                ',',
                Lists::map(self::value(...), $value),
            ) . ']',
            \is_array($value) => self::object(self::named($value)),
            default => 'null',
        };
    }

    /**
     * The members of the object `value` is, by their names; none where it is empty, which is the
     * object `{}`.
     *
     * @param array<array-key, mixed> $value
     *
     * @return array<string, mixed>
     */
    private static function named(#[SensitiveParameter] array $value): array
    {
        $named = [];
        foreach ($value as $name => $member) {
            $named[(string) $name] = $member;
        }

        return $named;
    }
}
