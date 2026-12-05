<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * A text read in each way a secret may be written in it: as JSON, a URL, a form, XML, Base64
 * and hexadecimal write one.
 *
 * @internal
 */
final class Readings
{
    /** The characters an entity names. */
    private const array ENTITIES = ['amp' => '&', 'lt' => '<', 'gt' => '>', 'quot' => '"', 'apos' => "'"];

    /** The signs a JSON escape stands for, where it is not the sign itself. */
    private const array SIGNS = ['n' => "\n", 'r' => "\r", 't' => "\t"];

    /**
     * `text` read in each way a secret may be written in it, where that is another text. A
     * secret is at least `shortest` bytes long.
     *
     * @return list<string>
     */
    public static function of(#[SensitiveParameter] string $text, int $shortest): array
    {
        $decodings = array_filter(
            [self::unescaped($text), rawurldecode($text), self::entities($text), strtr($text, '+', ' ')],
            static fn(string $reading): bool => $reading !== $text,
        );
        $all = [
            ...$decodings,
            ...array_map(static fn(int $skip): string => self::fromBase64($text, $shortest, $skip), [0, 1, 2, 3]),
            ...array_map(static fn(int $skip): string => self::fromHex($text, $shortest, $skip), [0, 1]),
        ];

        return array_values(array_filter($all, static fn(string $reading): bool => $reading !== ''));
    }

    /**
     * `\/` and `/`, as JSON writes a character. A `\u` with four digits that are no character
     * stays as it is, and so do the digits, which hold no escape.
     */
    private static function unescaped(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace_callback(
            '/\\\\(?:u([0-9A-Fa-f]{4})|(?!u[\s\S]{4})([\s\S]))/',
            static fn(array $escape): string => isset($escape[2])
                ? self::SIGNS[$escape[2]] ?? $escape[2]
                : Bytes::character(Bytes::hex($escape[1])) ?? $escape[0],
            $text,
        );
    }

    /**
     * `&amp;` and `&#x2F;`, as XML and HTML write a character. A name is shorter than eight
     * bytes, and has no `&` in it: none that is read has one.
     */
    private static function entities(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace_callback(
            '/&([^;&]{0,7});/',
            static fn(array $entity): string => self::ENTITIES[$entity[1]] ?? self::numbered($entity[1]) ?? $entity[0],
            $text,
        );
    }

    /** The character a numbered entity, without its `&` and `;`, names. */
    private static function numbered(#[SensitiveParameter] string $name): ?string
    {
        if (preg_match('/\A#[xX](.*)\z/s', $name, $digits) === 1) {
            return Bytes::character(Bytes::hex($digits[1]));
        }

        return preg_match('/\A#\+?([0-9]+)\z/', $name, $decimal) === 1 ? Bytes::character((int) $decimal[1]) : null;
    }

    /**
     * What the runs of Base64 in `text` say, read from the character `skip` of each: a run may
     * start before the secret's own does, as after a `/`, and one of four places is where that
     * begins a byte. A run is read without its padding, and with bits left over.
     */
    private static function fromBase64(#[SensitiveParameter] string $text, int $shortest, int $skip): string
    {
        // A mail breaks its Base64 in lines, and a URL has signs of its own for it.
        $written = strtr(str_replace(["\r", "\n"], '', $text), '-_', '+/');
        $out = '';
        preg_match_all('#[A-Za-z0-9+/]+#', $written, $runs);
        foreach ($runs[0] as $run) {
            if (\strlen($run) >= $shortest && \strlen($run) >= $skip) {
                $run = substr($run, $skip);
                // One character is not enough for a byte.
                $whole = \strlen($run) - (\strlen($run) % 4 === 1 ? 1 : 0);
                $out .= base64_decode(substr($run, 0, $whole), true);
            }
        }

        return $out;
    }

    /** What the runs of hexadecimal digits in `text` say, read from the digit `skip` of each. */
    private static function fromHex(#[SensitiveParameter] string $text, int $shortest, int $skip): string
    {
        $out = '';
        preg_match_all('/[0-9A-Fa-f]+/', $text, $runs);
        foreach ($runs[0] as $run) {
            if (\strlen($run) >= $shortest && \strlen($run) >= $skip) {
                $pairs = intdiv(\strlen($run) - $skip, 2) * 2;
                $out .= (string) hex2bin(substr($run, $skip, $pairs));
            }
        }

        return $out;
    }
}
