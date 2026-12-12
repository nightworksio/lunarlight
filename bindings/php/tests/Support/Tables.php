<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

/**
 * The constants of a component's Rust crate, so that a test can hold the extension to them.
 *
 * A unit test of the crate writes its patterns, word lists and limits into `tables.json` at its
 * root, and fails when that file is not what they are, so a test reads them from there, without
 * copying them and without reading the Rust source.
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
