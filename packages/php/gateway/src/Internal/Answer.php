<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\Response;
use SensitiveParameter;

/**
 * What the answer to a request for a connection says beside its body.
 *
 * @internal
 */
final class Answer
{
    /** The most seconds a wait can be in Rust, 2^64 and less, which the crate refuses past. */
    private const float LONGEST = 18_446_744_073_709_551_616.0;

    /** The body of `response`, where it was read and is UTF-8. */
    public static function body(#[SensitiveParameter] Response $response): ?string
    {
        $body = $response->body();

        return $body !== null && Utf8::is($body) ? $body : null;
    }

    /**
     * How long the `Retry-After` of `response` asks to wait, in microseconds: the seconds it
     * names, or the time from the response's `Date` to the date it names.
     *
     * The seconds are decimal digits, with a fraction where a service writes one: `120`, `1.5`.
     * No sign, exponent or word is read as a number, so every language that reads the field reads
     * the same wait. The wait is the service's own word and has no ceiling but the last instant.
     */
    public static function retryAfter(#[SensitiveParameter] Response $response): ?int
    {
        $after = $response->header('retry-after');
        if ($after === null || !Utf8::is($after)) {
            return null;
        }
        $after = Text::trimmed($after);
        if (\strlen($after) <= 64 && preg_match('/^[0-9]+(?:\.[0-9]+)?\z/', $after) === 1) {
            $seconds = (float) $after;

            return $seconds < self::LONGEST ? Time::named($seconds) : null;
        }
        $at = HttpDate::seconds($after);
        $date = HttpDate::seconds($response->header('date') ?? '');

        return $at === null || $date === null || $at < $date ? null : ($at - $date) * 1_000_000;
    }
}
