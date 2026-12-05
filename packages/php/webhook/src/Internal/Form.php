<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use SensitiveParameter;

/**
 * The fields of a form or a query, in the order they are written.
 *
 * `parse_str()` renames fields and makes lists of them, and what is signed is their names as
 * they were sent.
 *
 * @internal
 */
final class Form
{
    /**
     * Each piece that is no UTF-8, and as much of it as could have begun a character. PHP's own
     * functions replace pieces of other lengths, or need an extension.
     */
    private const string NOT_UTF8 = '/(?:[\x00-\x7F]++|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|\xED[\x80-\x9F][\x80-\xBF]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})++(*SKIP)(*FAIL)'
        . '|\xE0[\xA0-\xBF]|\xED[\x80-\x9F]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]?'
        . '|[\xF1-\xF3][\x80-\xBF]{1,2}|\xF4[\x80-\x8F][\x80-\xBF]?|[\x80-\xFF]/';

    /** The character that stands for one that could not be read. */
    private const string REPLACEMENT = "\u{FFFD}";

    /** @return list<array{string, string}> the name and the value of each */
    public static function fields(#[SensitiveParameter] string $written): array
    {
        $fields = [];
        foreach (explode('&', $written) as $field) {
            if ($field !== '') {
                [$name, $value] = Text::cut($field, '=') ?? [$field, ''];
                $fields[] = [self::text($name), self::text($value)];
            }
        }

        return $fields;
    }

    private static function text(#[SensitiveParameter] string $written): string
    {
        return (string) preg_replace(self::NOT_UTF8, self::REPLACEMENT, urldecode($written));
    }
}
