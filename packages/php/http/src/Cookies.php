<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/** The `Cookie` header a request carries, read and written as the Rust crate's `cookies` does. */
final class Cookies
{
    /** The most bytes of a `Cookie` header that are read. */
    public const int MOST_BYTES = 16 << 10;

    /**
     * The cookies of a `Cookie` header, each a name and a value held as a secret, in the order
     * written; none where the header is longer than {@see Cookies::MOST_BYTES}. A pair without an
     * `=` or with an empty name is read past; a value keeps its quotes, and a name written twice is
     * kept twice.
     *
     * @return list<array{string, Secret}>
     */
    public static function read(#[SensitiveParameter] string $header): array
    {
        if (\strlen($header) > self::MOST_BYTES) {
            return [];
        }
        $cookies = [];
        foreach (explode(';', $header) as $pair) {
            $parts = explode('=', $pair, 2);
            $name = trim($parts[0], " \t");
            if (\count($parts) === 2 && $name !== '') {
                $cookies[] = [$name, Secret::of(trim($parts[1], " \t"))];
            }
        }

        return $cookies;
    }

    /**
     * A `Cookie` header carrying `pairs`, each a name and its value: `a=1; b=2`.
     *
     * @param list<array{string, Secret}> $pairs
     *
     * @throws CookieError where a name is no token or a value holds a byte a cookie does not
     */
    public static function header(#[SensitiveParameter] array $pairs): SecretText
    {
        $header = SecretText::empty();
        foreach ($pairs as $at => [$name, $value]) {
            SetCookie::check($name, $value);
            $header = $header->then(($at === 0 ? '' : '; ') . "{$name}=")->thenSecret($value);
        }

        return $header;
    }
}
