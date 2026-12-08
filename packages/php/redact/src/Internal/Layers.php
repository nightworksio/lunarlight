<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Bytes\Pcre;
use SensitiveParameter;

/**
 * The gate's own reading of a text, unless the extension reads it: as it is, and as JSON, a
 * URL, a form, XML and HTML, Base64 in either alphabet and hexadecimal write one.
 *
 * It shares no code with the redactor's rules: a fault in what removes a secret must not also
 * hide it.
 *
 * @internal
 */
final class Layers
{
    /** The longest name of an entity of XML that is read, `;` excluded. */
    private const int LONGEST_ENTITY = 7;

    /** What each entity XML and HTML write by a name stands for. */
    private const array NAMED = ['amp' => '&', 'lt' => '<', 'gt' => '>', 'quot' => '"', 'apos' => "'"];

    /**
     * Whether `text` holds one of `secrets`, of which the shortest is `shortest` bytes long,
     * read again as many as `depth` times.
     *
     * @param list<string> $secrets
     */
    public static function within(
        #[SensitiveParameter]
        array $secrets,
        int $shortest,
        #[SensitiveParameter]
        string $text,
        int $depth,
    ): bool {
        foreach ($secrets as $secret) {
            if (str_contains($text, $secret)) {
                return true;
            }
        }
        if ($depth === 0) {
            return false;
        }
        foreach (self::readings($text, $shortest) as $reading) {
            if (self::within($secrets, $shortest, $reading, $depth - 1)) {
                return true;
            }
        }

        return false;
    }

    /**
     * `text` read in each way a secret may be written in it, where that is another text. A
     * secret is at least `shortest` long.
     *
     * @return list<string>
     */
    private static function readings(#[SensitiveParameter] string $text, int $shortest): array
    {
        $decoded = array_filter(
            [
                self::decoded($text, '\\'),
                self::decoded($text, '%'),
                self::decoded($text, '&'),
                strtr($text, '+', ' '),
            ],
            static fn(string $reading): bool => $reading !== $text,
        );
        $readings = [
            ...$decoded,
            ...array_map(static fn(int $skip): string => self::fromBase64($text, $shortest, $skip), [0, 1, 2, 3]),
            ...array_map(static fn(int $skip): string => self::fromHex($text, $shortest, $skip), [0, 1]),
        ];

        return array_values(array_filter($readings, static fn(string $reading): bool => $reading !== ''));
    }

    /**
     * `text` with what each escape that starts with `sign` says in its place: `\` as JSON writes
     * one, `%` as a URL does and `&` as XML does.
     */
    private static function decoded(#[SensitiveParameter] string $text, #[SensitiveParameter] string $sign): string
    {
        $out = '';
        $from = 0;
        $at = strpos($text, $sign);
        while ($at !== false) {
            $read = match ($sign) {
                '\\' => self::escape($text, $at),
                '%' => self::percent($text, $at),
                default => self::entity($text, $at),
            };
            if ($read === null) {
                $at = strpos($text, $sign, $at + 1);
            } else {
                $out .= substr($text, $from, $at - $from) . $read[0];
                $from = $at + $read[1];
                $at = strpos($text, $sign, $from);
            }
        }

        return $out . substr($text, $from);
    }

    /** The UTF-8 of the character `code` is, or nothing where it is none. */
    private static function character(int $code): ?string
    {
        if (($code >= 0xD800 && $code <= 0xDFFF) || $code > 0x10FFFF) {
            return null;
        }

        return match (true) {
            $code < 0x80 => \chr($code),
            $code < 0x800 => \chr(0xC0 | $code >> 6) . \chr(0x80 | $code & 0x3F),
            $code < 0x10000 => \chr(0xE0 | $code >> 12) . \chr(0x80 | $code >> 6 & 0x3F) . \chr(0x80 | $code & 0x3F),
            default => \chr(0xF0 | $code >> 18) . \chr(0x80 | $code >> 12 & 0x3F)
                . \chr(0x80 | $code >> 6 & 0x3F) . \chr(0x80 | $code & 0x3F),
        };
    }

    /**
     * `\/` and `/`, as JSON writes a character.
     *
     * @return ?array{string, int}
     */
    private static function escape(#[SensitiveParameter] string $text, int $at): ?array
    {
        if (\strlen($text) - $at >= 6 && $text[$at + 1] === 'u') {
            $digits = substr($text, $at + 2, 4);
            $said = ctype_xdigit($digits) ? self::character((int) hexdec($digits)) : null;

            return $said === null ? null : [$said, 6];
        }
        if ($at + 1 === \strlen($text)) {
            return null;
        }
        $sign = $text[$at + 1];

        return [['n' => "\n", 'r' => "\r", 't' => "\t"][$sign] ?? $sign, 2];
    }

    /**
     * `%2F`, as a URL and a form write a byte.
     *
     * @return ?array{string, int}
     */
    private static function percent(#[SensitiveParameter] string $text, int $at): ?array
    {
        $digits = substr($text, $at + 1, 2);

        return \strlen($digits) === 2 && ctype_xdigit($digits) ? [\chr((int) hexdec($digits)), 3] : null;
    }

    /**
     * `&amp;` and `&#x2F;`, as XML and HTML write a character.
     *
     * @return ?array{string, int}
     */
    private static function entity(#[SensitiveParameter] string $text, int $at): ?array
    {
        $end = strpos(substr($text, $at + 1, self::LONGEST_ENTITY + 1), ';');
        if ($end === false) {
            return null;
        }
        $name = substr($text, $at + 1, $end);
        $said = self::NAMED[$name] ?? match (1) {
            preg_match('/^#[xX][0-9A-Fa-f]*$/D', $name) => self::character((int) hexdec('0' . substr($name, 2))),
            preg_match('/^#\+?[0-9]+$/D', $name) => self::character((int) substr($name, 1)),
            default => null,
        };

        return $said === null ? null : [$said, $end + 2];
    }

    /**
     * What the runs of Base64 in `text` say, read from the character `skip` of each: a run may
     * start before the secret's own does, as after a `/`, and one of four places is where that
     * begins a byte.
     */
    private static function fromBase64(#[SensitiveParameter] string $text, int $shortest, int $skip): string
    {
        // A mail breaks its Base64 in lines, and a URL has signs of its own for it.
        $written = strtr(str_replace(["\r", "\n"], '', $text), '-_', '+/');
        $out = '';
        foreach (Pcre::pieces('/[^A-Za-z0-9+\/]/', $written) as $run) {
            if (\strlen($run) >= $shortest && \strlen($run) >= $skip) {
                $run = substr($run, $skip);
                // One character is not enough for a byte.
                $whole = \strlen($run) % 4 === 1 ? substr($run, 0, -1) : $run;
                $out .= (string) base64_decode($whole, true);
            }
        }

        return $out;
    }

    /** What the runs of hexadecimal digits in `text` say, read from the digit `skip` of each. */
    private static function fromHex(#[SensitiveParameter] string $text, int $shortest, int $skip): string
    {
        $out = '';
        foreach (Pcre::pieces('/[^0-9A-Fa-f]/', $text) as $run) {
            if (\strlen($run) >= $shortest) {
                $pairs = substr($run, $skip);
                $out .= (string) hex2bin(substr($pairs, 0, \strlen($pairs) - \strlen($pairs) % 2));
            }
        }

        return $out;
    }
}
