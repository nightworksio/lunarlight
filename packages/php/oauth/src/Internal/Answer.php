<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use Lunarlight\Http\Response;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\JsonObject;
use Lunarlight\Json\Limits;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use Lunarlight\OAuth\Token;
use SensitiveParameter;

/**
 * What every answer of an OAuth service is read through: its status, its size, and its body as
 * one JSON object, each member once.
 *
 * @internal
 */
final class Answer
{
    /**
     * How deep an answer may nest. A token answer and a provider's metadata are flat objects of
     * strings, numbers and lists; a member a service adds, such as RFC 9396's
     * `authorization_details`, nests a few levels more.
     */
    private const int MOST_DEPTH = 16;

    /** The longest error code a refusal is named by. */
    private const int MOST_CODE = 64;

    /**
     * The body of `response`, where it is no refusal and is not too long.
     *
     * @throws Failure {@see Reason::Busy} for `429` and `503`, with the wait the service asked for;
     *                 {@see Reason::Refused} for any other status that is no success, named by its
     *                 error code where the body names one; and {@see Reason::TooLarge} where the
     *                 body of a success was dropped or is longer than {@see Token::MOST_ANSWER_BYTES}
     */
    public static function body(#[SensitiveParameter] Response $response): string
    {
        if ($response->status === 429 || $response->status === 503) {
            throw new Failure(Reason::Busy, $response->status, retryAfter: $response->retryAfter());
        }
        $body = $response->body !== null && \strlen($response->body) <= Token::MOST_ANSWER_BYTES
            ? $response->body
            : null;
        if ($response->status < 200 || $response->status >= 300) {
            throw self::refusal($response->status, $body ?? '');
        }

        return $body ?? throw new Failure(Reason::TooLarge);
    }

    /**
     * The refusal `body` answered with `status` names: its error code, where it is a short word of
     * lower-case letters and `_`, and the first of the `error_codes` some services add. Its
     * description is never read: it is free text, and may repeat what it was sent.
     */
    public static function refusal(int $status, #[SensitiveParameter] string $body): Failure
    {
        $root = self::read($body);
        if ($root === null) {
            return new Failure(Reason::Refused, $status);
        }
        $code = $root->member('error');
        $codes = $root->member('error_codes');
        $first = \is_array($codes) ? $codes[0] ?? null : null;
        $number = $first instanceof JsonNumber ? self::count($first->written) : null;

        return new Failure(Reason::Refused, $status, \is_string($code) && self::isCode($code) ? $code : null, $number);
    }

    /** Whether `code` names a refusal the way OAuth names one. */
    public static function isCode(#[SensitiveParameter] string $code): bool
    {
        return \strlen($code) <= self::MOST_CODE && preg_match('/^[a-z_]+$/D', $code) === 1;
    }

    /**
     * `body`, read as one JSON object in which no member is named twice.
     *
     * A member named twice is read as the first by some readers and the last by others, so an
     * answer that has one means two things, and is refused.
     *
     * @throws Failure {@see Reason::Malformed} where it is not UTF-8, not JSON, deeper than is read,
     *                 no object, or names a member twice
     */
    public static function object(#[SensitiveParameter] string $body): JsonObject
    {
        return self::read($body) ?? throw new Failure(Reason::Malformed);
    }

    /**
     * The text of the member `name` of `root`, where it has one.
     *
     * @throws Failure {@see Reason::Malformed} where the member is there and is no string
     */
    public static function text(JsonObject $root, string $name): ?string
    {
        $value = $root->member($name);

        return $value === null || \is_string($value) ? $value : throw new Failure(Reason::Malformed);
    }

    /**
     * The whole number `digits` writes, in decimal digits alone, or null where it writes none or
     * one past the largest a PHP integer holds.
     */
    public static function count(#[SensitiveParameter] string $digits): ?int
    {
        if (preg_match('/^[0-9]+$/D', $digits) !== 1) {
            return null;
        }
        $digits = ltrim($digits, '0');
        $most = (string) \PHP_INT_MAX;
        $fits = \strlen($digits) < \strlen($most)
            || (\strlen($digits) === \strlen($most) && strcmp($digits, $most) <= 0);

        return $fits ? (int) $digits : null;
    }

    /**
     * `body` as one JSON object, or null where it is not one: every refusal of the strict reader,
     * a member named twice among them, makes an answer malformed alike.
     */
    private static function read(#[SensitiveParameter] string $body): ?JsonObject
    {
        try {
            $read = Json::read($body, new Limits()->depth(self::MOST_DEPTH));
        } catch (JsonError) {
            return null;
        }

        return $read instanceof JsonObject ? $read : null;
    }
}
