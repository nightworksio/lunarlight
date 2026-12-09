<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * A file's lines as Rust's `str::lines` reads them: split at each `\n`, a `\r` before it
 * dropped, and a line break that ends the file opening no line after it.
 *
 * @internal
 */
final class Lines
{
    /** @return list<string> */
    public static function of(#[SensitiveParameter] string $text): array
    {
        $lines = explode("\n", $text);
        $last = array_pop($lines);
        $lines = Lists::map(
            static fn(
                #[SensitiveParameter]
                string $line,
            ): string => str_ends_with($line, "\r") ? substr($line, 0, -1) : $line,
            $lines,
        );
        if ($last !== '') {
            $lines[] = $last;
        }

        return $lines;
    }

    /**
     * Whether every character of `text`, which is UTF-8, is Unicode's white space, as Rust's
     * `char::is_whitespace` reads it.
     */
    public static function blank(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/\P{White_Space}/u', $text) === 0;
    }
}
