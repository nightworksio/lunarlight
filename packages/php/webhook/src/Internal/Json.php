<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use SensitiveParameter;

/**
 * JSON that somebody else wrote, so none of it has to be what it should be.
 *
 * It is read as the Rust implementation reads it, so that a delivery gets the same answer in every
 * language: what that refuses is refused here too, where `json_decode` would take it.
 *
 * @internal
 */
final class Json
{
    /** How many lists and objects one may be within. What is deeper is nobody's delivery. */
    private const int DEEPEST = 127;

    /**
     * What an object holds, and nothing of any other value. Null where it is not JSON.
     *
     * @return ?array<mixed>
     */
    public static function read(#[SensitiveParameter] string $json): ?array
    {
        // `json_decode` counts the values within the deepest list or object as one level more.
        $value = json_decode($json, true, self::DEEPEST + 1);
        if (json_last_error() !== JSON_ERROR_NONE || self::endless($value)) {
            return null;
        }

        return \is_array($value) ? $value : [];
    }

    /** @param array<mixed> $object */
    public static function text(#[SensitiveParameter] array $object, string $name): ?string
    {
        $value = $object[$name] ?? null;

        return \is_string($value) ? $value : null;
    }

    /** Whether `value` holds a number past the largest there is, which `json_decode` reads as infinite. */
    private static function endless(#[SensitiveParameter] mixed $value): bool
    {
        $endless = false;
        $values = [$value];
        array_walk_recursive($values, static function (#[SensitiveParameter] mixed $leaf) use (&$endless): void {
            $endless = $endless || \in_array($leaf, [INF, -INF], true);
        });

        return $endless;
    }
}
