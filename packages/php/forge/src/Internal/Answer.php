<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Http\Response;
use SensitiveParameter;

/**
 * What a forge answered: a body to read, or a refusal told by its kind.
 *
 * @internal
 */
final class Answer
{
    /** The most characters of what a forge said of a refusal that are kept: a sentence or two, and never a page. */
    public const int MOST_SAID = 512;

    /**
     * The body of `response` where it answered what was asked, a success read whole.
     *
     * @throws ForgeError the refusal it is, or {@see Kind::TooLong} where the body was longer than
     *                    the request reads
     */
    public static function checked(Forge $forge, Response $response): string
    {
        if (!$response->succeeded()) {
            throw self::refused($forge, $response);
        }

        return $response->body ?? throw new ForgeError(Kind::TooLong);
    }

    /**
     * The refusal `response` is, which did not succeed: the rate limit reached, with how long until
     * it resets where the forge said, by its `Retry-After` or else its reset; a token missing or
     * refused; one without the permission; or any other status. Each keeps what the forge said.
     */
    public static function refused(Forge $forge, Response $response): ForgeError
    {
        $said = self::said($response);
        if (self::limited($forge, $response, $said)) {
            return new ForgeError(Kind::RateLimited, $response->status, wait: $response->rateLimitWait(), said: $said);
        }
        $kind = match ($response->status) {
            401 => Kind::Unauthorized,
            403 => Kind::Forbidden,
            default => Kind::Answered,
        };

        return new ForgeError($kind, $response->status, said: $said);
    }

    /**
     * Whether `response` says the forge's rate limit was reached: a `429` on every forge, and a
     * `403` asking to retry after a while, saying no request is left, or on GitHub saying in its
     * message that a rate limit was exceeded, as GitHub, GitHub Enterprise Server and GHE.com send
     * their primary and secondary limits. A `403` that says none of these is a token without the
     * permission.
     */
    private static function limited(Forge $forge, Response $response, #[SensitiveParameter] ?string $said): bool
    {
        $told = $forge === Forge::GitHub && $response->status === 403 && $said !== null
            && str_contains(strtolower($said), 'rate limit');

        return $response->rateLimited() || $told;
    }

    /**
     * What `response`'s body says of the refusal, where it says anything: its `message`, or else its
     * `error`, as GitLab names an OAuth refusal; a message that is not a text, such as GitLab's
     * fields and what is wrong with each, written as its JSON.
     */
    private static function said(Response $response): ?string
    {
        if ($response->body === null) {
            return null;
        }
        try {
            $members = Read::members(Read::root($response->body), ['message', 'error']);
            $value = Read::maybe($members, 'message') ?? Read::maybe($members, 'error');
            $text = match (true) {
                $value === null => null,
                $value->kind === 'string' => Read::textOf($value),
                default => Compact::written($value),
            };
        } catch (ForgeError) {
            return null;
        }
        if ($text === null) {
            return null;
        }
        $text = mb_substr($text, 0, self::MOST_SAID, 'UTF-8');

        return preg_match('/^\p{White_Space}*$/uD', $text) === 1 ? null : $text;
    }
}
