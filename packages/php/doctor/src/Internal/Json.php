<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Doctor\Report;
use SensitiveParameter;

/**
 * A report as one JSON document, written as every implementation writes it: `"` and `\` behind
 * a backslash, a control character as its short escape or as `\u00xx`, and every other
 * character as itself.
 *
 * @internal
 */
final class Json
{
    public static function of(Report $report, bool $pretty): string
    {
        return self::encoded($report, $pretty);
    }

    /** `value` as JSON written that way: one line, or indented by two spaces where `pretty`. */
    public static function encoded(#[SensitiveParameter] mixed $value, bool $pretty): string
    {
        $json = json_encode(
            $value,
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS
                | JSON_INVALID_UTF8_SUBSTITUTE | ($pretty ? JSON_PRETTY_PRINT : 0),
        );

        // PHP indents by four spaces, and the format by two. A string holds no line break of its
        // own, so each line starts with its indentation, and half of it is all that is taken.
        return $pretty ? implode("\n", Lists::map(
            static fn(#[SensitiveParameter] string $line): string => substr($line, intdiv(strspn($line, ' '), 2)),
            explode("\n", $json),
        )) : $json;
    }
}
