<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Config\Internal\Lines;
use SensitiveParameter;

/**
 * The first line of a file the caller writes whole, which starts with its prefix, such as
 * `# app wrote this; sha256 `, and ends with the SHA-256 of the rest, as the Rust crate's `Marker`
 * writes it.
 *
 * The digest is computed one way in every language: the marked line is the file's first line, up to
 * and not including the first `\n`, a `\r` before which is part of the line end; the digest is
 * SHA-256 of every byte after that `\n`, as they are, written as 64 lower-case hexadecimal digits
 * straight after the prefix, with nothing after them on the line.
 */
final readonly class Marker
{
    /** @throws ConfigError `marks` where the prefix says nothing or holds a line end */
    public function __construct(public string $prefix)
    {
        if (Lines::trimmed($prefix) === '' || Lines::breaks($prefix)) {
            throw new ConfigError(Reason::Marks);
        }
    }

    /** `rest` with the marked line before it, ended with the first line end of `rest`, or `\n`. */
    public function mark(#[SensitiveParameter] string $rest): string
    {
        return $this->prefix . hash('sha256', $rest) . Lines::end($rest) . $rest;
    }

    /** Whose `text` is. */
    public function check(#[SensitiveParameter] string $text): Standing
    {
        $break = strpos($text, "\n");
        $first = $break === false ? $text : substr($text, 0, $break);
        $first = str_ends_with($first, "\r") ? substr($first, 0, -1) : $first;
        if (!str_starts_with($first, $this->prefix)) {
            return Standing::unmarked();
        }
        $rest = $break === false ? '' : substr($text, $break + 1);
        $written = substr($first, \strlen($this->prefix));

        return $break !== false && $written === hash('sha256', $rest) ? Standing::ours($rest) : Standing::changed();
    }
}
