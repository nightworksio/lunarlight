<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use Exception;

/**
 * What the dumps that read past `__debugInfo` show of an object, so that a test can hold a class
 * that keeps a secret out of `print_r` to keeping it out of them too.
 *
 * `var_export`, a cast to an array and `serialize` read every property, private ones among them,
 * and `json_encode` reads the public ones. A class keeps what a caller handed it out of them by
 * holding it in a `SensitiveParameterValue`, which each of them writes as nothing and which refuses
 * to be serialised.
 */
final class Dumps
{
    /**
     * Everything `var_export` writes of `value` and of its cast to an array, what `json_encode`
     * writes and, where it serialises, what `serialize` writes: a test asserts that the secret
     * `value` holds is not in it.
     */
    public static function of(object $value): string
    {
        try {
            $serialised = serialize($value);
        } catch (Exception) {
            $serialised = '';
        }

        // Which comes first says nothing: a test asks what is in them, never where.
        return implode('', [
            var_export($value, true),
            var_export((array) $value, true),
            json_encode($value),
            $serialised,
        ]);
    }
}
