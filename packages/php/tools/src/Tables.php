<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

/**
 * The constants of a component's Rust crate, so that a test can hold a PHP package to them.
 *
 * The patterns, the word lists and the limits of an engine are written in both languages. A
 * unit test of the crate writes them into `tables.json` at its root, and fails when that file
 * is not what they are, so reading them from there is what keeps the two from drifting, without
 * reading the Rust source.
 */
final class Tables
{
    /**
     * Every table of the crate of `component`, by the name of its constant.
     *
     * @return array<string, mixed>
     */
    public static function of(string $component): array
    {
        $path = Files::repository("crates/lunarlight-{$component}/tables.json");
        $tables = json_decode(Files::read($path), true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($tables));

        /** @var array<string, mixed> $tables */
        return $tables;
    }
}
