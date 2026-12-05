<?php

declare(strict_types=1);

// The functions the engine looks along a text with, counting what they look at. A function
// that is called without its namespace is looked for here first.

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\Tests\Work;

function strspn(string $text, string $like, int $at = 0, ?int $length = null): int
{
    $found = \strspn($text, $like, $at, $length);
    Work::$bytes += $found + 1;

    return $found;
}

function strcspn(string $text, string $unlike, int $at = 0, ?int $length = null): int
{
    $found = \strcspn($text, $unlike, $at, $length);
    Work::$bytes += $found + 1;

    return $found;
}

function rtrim(string $text, string $like): string
{
    Work::$bytes += \strlen($text) + 1;

    return \rtrim($text, $like);
}

function ltrim(string $text, string $like): string
{
    Work::$bytes += \strlen($text) + 1;

    return \ltrim($text, $like);
}

function strtolower(string $text): string
{
    Work::$bytes += \strlen($text) + 1;

    return \strtolower($text);
}

function substr(string $text, int $at, ?int $length = null): string
{
    $part = \substr($text, $at, $length);
    Work::$bytes += \strlen($part) + 1;

    return $part;
}

/**
 * The offset is named as PHP names it, as the engine passes it by name.
 *
 * @param ?array<mixed> $found
 */
function preg_match(string $pattern, string $text, ?array &$found = null, int $flags = 0, int $offset = 0): int|false
{
    Work::$bytes += \strlen($text) - $offset + 1;

    return \preg_match($pattern, $text, $found, $flags, $offset);
}
