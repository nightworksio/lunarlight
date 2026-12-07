<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use Lunarlight\Json\Json;
use SensitiveParameter;

/**
 * A document written as JSON text, its members in the order given, as the Rust crate writes it:
 * the order is the document's own, the same bytes in every language.
 *
 * @internal
 */
final class Write
{
    /** `text` as a JSON string, as {@see Json::quoted()} writes one. */
    public static function string(#[SensitiveParameter] string $text): string
    {
        return Json::quoted($text);
    }

    /**
     * `items`, each JSON text already, as a JSON array.
     *
     * @param list<string> $items
     */
    public static function array(#[SensitiveParameter] array $items): string
    {
        return '[' . implode(',', $items) . ']';
    }

    /**
     * `members`, each a key and its value as JSON text, as a JSON object in the order they are
     * given. A member whose value is `null` is left out.
     *
     * @param list<array{string, ?string}> $members
     */
    public static function object(#[SensitiveParameter] array $members): string
    {
        $written = [];
        foreach ($members as [$key, $value]) {
            if ($value !== null) {
                $written[] = self::string($key) . ':' . $value;
            }
        }

        return '{' . implode(',', $written) . '}';
    }

    /**
     * `text` as a JSON string, or nothing where there is none.
     */
    public static function maybe(#[SensitiveParameter] ?string $text): ?string
    {
        return $text === null ? null : self::string($text);
    }
}
