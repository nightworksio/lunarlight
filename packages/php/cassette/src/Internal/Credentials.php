<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Cassette\Cassette;
use SensitiveParameter;

/**
 * The headers that carry credentials, and what of their value is one.
 *
 * A list of this package's own, beside the keys of the redactor: the leak gate asks it, and what
 * is to find a fault in the scrubbing cannot have the same one.
 *
 * @internal
 */
final class Credentials
{
    /** Headers whose value is a credential. */
    public const array HEADERS = [
        'api-key',
        'apikey',
        'authorization',
        'cookie',
        'private-token',
        'proxy-authorization',
        'set-cookie',
        'x-access-token',
        'x-amz-security-token',
        'x-api-key',
        'x-auth-token',
        'x-goog-api-key',
        'x-vault-token',
    ];

    /**
     * How long a credential is, in bytes, that nobody said was a secret, before it is looked for
     * elsewhere. A cookie may say `nl`, and that is in every other word.
     */
    public const int TELLING = 16;

    /** Whether the header `name` carries a credential. */
    public static function carries(string $name): bool
    {
        return \in_array(strtolower(str_replace('_', '-', Text::trim($name))), self::HEADERS, true);
    }

    /** The value of the header `name` with a marker for the credential in it. */
    public static function masked(string $name, #[SensitiveParameter] string $value): string
    {
        $masked = '';
        foreach (self::pieces($name, $value) as [$piece, $secret]) {
            $masked .= $secret && $piece !== '' && !Marked::alone($piece) ? Cassette::REDACTED : $piece;
        }

        return $masked;
    }

    /**
     * The credentials in the value of the header `name` that are long enough to be told apart.
     *
     * @return list<string>
     */
    public static function held(string $name, #[SensitiveParameter] string $value): array
    {
        $held = [];
        foreach (self::pieces($name, $value) as [$piece, $secret]) {
            if ($secret && \strlen($piece) >= self::TELLING && !Marked::alone($piece)) {
                $held[] = $piece;
            }
        }

        return $held;
    }

    /**
     * The value of the header `name`, which {@see Credentials::carries()} a credential, in
     * pieces, each with whether it is one: what says how it is sent, such as `Bearer `, stays.
     *
     * @return list<array{string, bool}>
     */
    private static function pieces(string $name, #[SensitiveParameter] string $value): array
    {
        switch (strtolower($name)) {
            case 'authorization':
            case 'proxy-authorization':
                [$scheme, $held] = self::after($value, ' ');

                return [[$scheme, false], [$held, true]];
            case 'set-cookie':
                $end = strpos($value, ';');
                $cut = $end === false ? \strlen($value) : $end;

                return [...self::pair(substr($value, 0, $cut)), [substr($value, $cut), false]];
            case 'cookie':
                $pieces = [];
                // Each cookie and the `;` after it, where one is.
                foreach (Pcre::pieces('/(?<=;)/', $value) as $cookie) {
                    $ended = str_ends_with($cookie, ';');
                    $pieces = [...$pieces, ...self::pair($ended ? substr($cookie, 0, -1) : $cookie)];
                    $pieces[] = [$ended ? ';' : '', false];
                }

                return $pieces;
            default:
                return [[$value, true]];
        }
    }

    /**
     * `text` cut after the first `sign` in it, or before it all where there is none.
     *
     * @return array{string, string}
     */
    private static function after(#[SensitiveParameter] string $text, #[SensitiveParameter] string $sign): array
    {
        $at = strpos($text, $sign);
        $cut = $at === false ? 0 : $at + 1;

        return [substr($text, 0, $cut), substr($text, $cut)];
    }

    /**
     * A cookie, as its name and `=`, and its value.
     *
     * @return list<array{string, bool}>
     */
    private static function pair(#[SensitiveParameter] string $cookie): array
    {
        [$name, $value] = self::after($cookie, '=');

        return [[$name, false], [$value, true]];
    }
}
