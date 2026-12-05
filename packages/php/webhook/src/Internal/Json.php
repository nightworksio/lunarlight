<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use SensitiveParameter;

/**
 * JSON that somebody else wrote, so none of it has to be what it should be.
 *
 * @internal
 */
final class Json
{
    /** How deep it is read. What is deeper is nobody's delivery, and the same in every language. */
    private const int DEEPEST = 127;

    /**
     * What an object holds, and nothing of any other value. Null where it is not JSON.
     *
     * @return ?array<mixed>
     */
    public static function read(#[SensitiveParameter] string $json): ?array
    {
        $value = json_decode($json, true, self::DEEPEST);

        return json_last_error() === JSON_ERROR_NONE ? (\is_array($value) ? $value : []) : null;
    }

    /** @param array<mixed> $object */
    public static function text(#[SensitiveParameter] array $object, string $name): ?string
    {
        $value = $object[$name] ?? null;

        return \is_string($value) ? $value : null;
    }
}
