<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Http\Internal\Field;
use SensitiveParameter;

/**
 * What a response's headers say, read as the Rust crate `lunarlight-http` reads them. The headers
 * are each name and value, in the order they were received.
 */
final class Headers
{
    /** The longest count of seconds read: anything longer is no wait. */
    private const int MOST = 64;

    /** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
    private const float LONGEST = 18_446_744_073_709_551_616.0;

    /**
     * Why the header `name: value` cannot be written as one header, or null where it can, as the
     * Rust crate's `Headers::unwritable` says: the rule every request's headers are held to, for
     * whatever else writes or reads one, such as a recording of a request.
     *
     * The name is a token of RFC 9110 (section 5.6.2). The value is a field-value of it (section
     * 5.5): no control byte but a tab, and no space or tab at either end. A carriage return, a line
     * feed or a NUL may end the header in a client that writes it as it is; another control byte is
     * refused by one client and sent by another; and a space at an end is trimmed by one and kept by
     * another. A byte past ASCII is kept, as RFC 9110 keeps it. The name is read first, and the
     * fault is at the first byte that breaks the rule; neither is repeated.
     */
    public static function unwritable(
        #[SensitiveParameter]
        string $name,
        #[SensitiveParameter]
        string $value,
    ): ?HeaderError {
        $named = 0;
        Field::token($name, $named);
        if ($named === 0 || $named < \strlen($name)) {
            return new HeaderError(HeaderKind::Name, $named);
        }
        // The leftmost of a space or a tab first, a control byte but a tab, or a space or a tab last:
        // `\z`, as `$` would also end before a line feed at the end.
        if (preg_match('/^[ \t]|[\x00-\x08\x0a-\x1f\x7f]|[ \t]\z/', $value, $fault, PREG_OFFSET_CAPTURE) === 1) {
            return new HeaderError(HeaderKind::Value, $fault[0][1]);
        }

        return null;
    }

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
        if ($after === null || !Utf8::is($after)) {
            return null;
        }
        // Rust's `str::trim` takes Unicode's white space from either end.
        $after = Text::trimmed($after);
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
