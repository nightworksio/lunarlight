<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * The fields of a form or a query, in the order they are written.
 *
 * `parse_str()` renames fields and makes lists of them, and what is signed, matched or
 * scrubbed is their names as they were sent.
 *
 * @internal
 */
final class Form
{
    /**
     * The name and the value of each field of `written`, decoded: `+` is a space, `%2F` its
     * byte, and what is then no UTF-8 is U+FFFD. A field without `=` has an empty value, and
     * nothing between two `&` is no field.
     *
     * @return list<array{string, string}>
     *
     * @throws PcreFailed
     */
    public static function fields(#[SensitiveParameter] string $written): array
    {
        $fields = [];
        foreach (explode('&', $written) as $field) {
            if ($field === '') {
                continue;
            }
            $at = strpos($field, '=');
            $fields[] = $at === false
                ? [self::decoded($field), '']
                : [self::decoded(substr($field, 0, $at)), self::decoded(substr($field, $at + 1))];
        }

        return $fields;
    }

    private static function decoded(#[SensitiveParameter] string $written): string
    {
        return Utf8::lossy(urldecode($written));
    }
}
