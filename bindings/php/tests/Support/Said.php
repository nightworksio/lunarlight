<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

/**
 * What an exception's `said()` answers, read as a test asks of it: a message the crate composes of
 * others, such as a fault within the place it is at, holds each of them among its arguments.
 */
final class Said
{
    /**
     * The id of what `said` holds, and of each message among its arguments, in the order they are
     * said.
     *
     * @return list<string>
     */
    public static function ids(mixed $said): array
    {
        if (!\is_array($said)) {
            return [];
        }
        $ids = \is_string($said['id'] ?? null) ? [$said['id']] : [];
        foreach (\is_array($said['arguments'] ?? null) ? $said['arguments'] : [] as $argument) {
            $ids = [...$ids, ...self::ids($argument)];
        }

        return $ids;
    }
}
