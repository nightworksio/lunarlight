<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\Spelling;
use SensitiveParameter;

/**
 * The spellings of a value as the code here writes them, unless the extension writes them.
 *
 * @internal
 */
final class Spelled
{
    /** How JSON escapes a character below U+0020 that has an escape of its own, and `"` and `\`. */
    private const array ESCAPES = [
        '"' => '\"',
        '\\' => '\\\\',
        "\n" => '\n',
        "\r" => '\r',
        "\t" => '\t',
        "\x08" => '\b',
        "\f" => '\f',
    ];

    /** `value` in `spelling`. */
    public static function of(Spelling $spelling, #[SensitiveParameter] string $value): string
    {
        return match ($spelling) {
            Spelling::Written => $value,
            Spelling::Url => rawurlencode($value),
            // `urlencode` writes `*` as `%2A`, and a `%2A` it writes is never part of another.
            Spelling::Form => str_replace('%2A', '*', urlencode($value)),
            // A form writes `+` for a space alone: a `+` of the value is `%2B`.
            Spelling::FormSpaced => str_replace(['%2A', '+'], ['*', '%20'], urlencode($value)),
            Spelling::Json => (string) preg_replace_callback(
                '/[\x00-\x1F"\\\\]/',
                static fn(array $sign): string => self::ESCAPES[$sign[0]] ?? \sprintf('\u%04x', \ord($sign[0])),
                $value,
            ),
            Spelling::Base64 => base64_encode($value),
            Spelling::Base64Unpadded => rtrim(base64_encode($value), '='),
            Spelling::Base64Url => strtr(base64_encode($value), '+/', '-_'),
            Spelling::Base64UrlUnpadded => rtrim(strtr(base64_encode($value), '+/', '-_'), '='),
        };
    }

    /**
     * `value` in every spelling, each text once, in the order of {@see Spelling::cases()}, and
     * where `eitherCase`, each followed by its lower case and then its upper case. A blank value
     * has none.
     *
     * @return list<string>
     */
    public static function all(#[SensitiveParameter] string $value, bool $eitherCase): array
    {
        if (Spelling::blank($value)) {
            return [];
        }
        $texts = [];
        foreach (Spelling::cases() as $spelling) {
            $text = self::of($spelling, $value);
            foreach ($eitherCase ? [$text, strtolower($text), strtoupper($text)] : [$text] as $cased) {
                $texts[$cased] = true;
            }
        }

        return array_map(strval(...), array_keys($texts));
    }
}
