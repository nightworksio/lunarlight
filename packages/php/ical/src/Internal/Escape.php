<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Ical\Text;
use SensitiveParameter;

/**
 * A parameter's value as RFC 6868 writes it and reads it: `^n` for a line break, `^'` for `"` and
 * `^^` for `^`, so that no value ends its line or its parameter.
 *
 * @internal
 */
final class Escape
{
    /**
     * `value` as a parameter's value is written: each line break as `^n`, `"` as `^'` and `^` as
     * `^^`, every other control character but the tab left out, and the whole quoted where it holds
     * `;`, `:` or `,`.
     *
     * @throws PcreFailed
     */
    public static function paramWritten(#[SensitiveParameter] string $value): string
    {
        $written = strtr(Text::lineBroken($value), ['"' => "^'", '^' => '^^', "\n" => '^n']);

        return strpbrk($written, ';:,') === false ? $written : "\"{$written}\"";
    }

    /**
     * The text a parameter's value says, its quotes already taken off: `^n` as a line break, `^'` as
     * `"` and `^^` as `^`. A `^` before anything else is kept as it is written.
     *
     * @throws PcreFailed
     */
    public static function paramRead(#[SensitiveParameter] string $value): string
    {
        return Pcre::replacedBy(
            "/\\^([n'^])/",
            static fn(
                #[SensitiveParameter]
                array $found,
            ): string => match ($found[1]) {
                'n' => "\n",
                "'" => '"',
                default => '^',
            },
            $value,
        );
    }
}
