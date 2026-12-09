<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * What a response's headers say, read as the Rust crate `lunarlight-http` reads them. The headers
 * are each name and value, in the order they were received.
 */
final class Headers
{
    /** The characters Rust's `str::trim` takes from either end: Unicode's white space. */
    private const string WHITE_SPACE = '[\x{9}-\x{d}\x{20}\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}'
        . '\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}]';

    /** The longest count of seconds read: anything longer is no wait. */
    private const int MOST = 64;

    /** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
    private const float LONGEST = 18_446_744_073_709_551_616.0;

    /**
     * The value of the header `name`, in any case of ASCII, where it was sent: the first, where it
     * was sent more than once. A second value of a header that has one is a sender contradicting
     * itself, not adding to what it said.
     *
     * @param list<array{string, string}> $headers
     */
    public static function first(#[SensitiveParameter] array $headers, string $name): ?string
    {
        foreach ($headers as [$named, $value]) {
            if (strcasecmp($named, $name) === 0) {
                return $value;
            }
        }

        return null;
    }

    /**
     * How long the `Retry-After` of a response with `headers` asks to wait, in seconds: the
     * seconds it names, or the time from the response's `Date` to the date it names.
     *
     * The seconds are decimal digits, with a fraction where a service writes one: `120`, `1.5`. No
     * sign, exponent or word is read as a number, so every language that reads the field reads
     * the same wait. The wait is the service's own word and has no ceiling: whoever waits decides
     * how long is too long. Null where it is not sent, names neither, is not UTF-8, or names a
     * date before the response's own or one where the response has no `Date`.
     *
     * @param list<array{string, string}> $headers
     */
    public static function retryAfter(#[SensitiveParameter] array $headers): ?float
    {
        $after = self::first($headers, 'retry-after');
        if ($after === null) {
            return null;
        }
        // The run at the end is tried only where a run starts: tried at every character, a long run
        // inside the field is read again from each of its characters by PCRE without its JIT.
        $after = preg_replace(
            '/^' . self::WHITE_SPACE . '++|(?<!' . self::WHITE_SPACE . ')' . self::WHITE_SPACE . '++$/uD',
            '',
            $after,
        );
        if ($after === null) {
            return null;
        }
        // White space is taken from either end, so no newline stands at the end of what is left.
        if (\strlen($after) <= self::MOST && preg_match('/\A[0-9]+(?:\.[0-9]+)?\z/', $after) === 1) {
            $seconds = (float) $after;

            return $seconds < self::LONGEST ? $seconds : null;
        }
        $at = HttpDate::seconds($after);
        $date = HttpDate::seconds(self::first($headers, 'date') ?? '');
        if ($at === null || $date === null || $at < $date) {
            return null;
        }

        return $at - $date;
    }
}
