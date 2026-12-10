<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Withholder;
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
    public static function checked(Forge $forge, #[SensitiveParameter] Response $response): string
    {
        if (!$response->succeeded()) {
            throw self::refused($forge, $response);
        }

        return $response->body() ?? throw new ForgeError(Kind::TooLong);
    }

    /**
     * The body of `response` to a write that is compared with what the branch holds, where it
     * succeeded.
     *
     * A conflict is told by each forge's own statuses: `409` and `412` on every forge; `422` on
     * GitHub and Forgejo, which GitHub answers a file made where one is, or a branch moved on from
     * the head a commit was made on, and Forgejo a sha that is not the file's; and `400` on GitLab,
     * which it answers a file made where one is or changed since the commit named, and on Forgejo,
     * which answers it a file removed at another sha. A `404` is what the write names not there.
     *
     * @throws ForgeError {@see Kind::Conflict} and {@see Kind::Missing} as above, and as
     *                    {@see Answer::checked()} throws otherwise
     */
    public static function written(Forge $forge, #[SensitiveParameter] Response $response): string
    {
        $status = $response->status;
        $kind = match (true) {
            \in_array($status, [409, 412], true),
            $status === 422 && $forge !== Forge::GitLab,
            $status === 400 && $forge !== Forge::GitHub => Kind::Conflict,
            $status === 404 => Kind::Missing,
            default => null,
        };

        return $kind === null
            ? self::checked($forge, $response)
            : throw new ForgeError($kind, $status, said: self::said($response));
    }

    /**
     * The refusal `response` is, which did not succeed: the rate limit reached, with how long until
     * it resets where the forge said, by its `Retry-After` or else its reset; a token missing or
     * refused; one without the permission; or any other status. Each keeps what the forge said.
     */
    private static function refused(Forge $forge, #[SensitiveParameter] Response $response): ForgeError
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
    private static function limited(
        Forge $forge,
        #[SensitiveParameter]
        Response $response,
        #[SensitiveParameter]
        ?string $said,
    ): bool {
        $told = $forge === Forge::GitHub && $response->status === 403 && $said !== null
            && str_contains(strtolower($said), 'rate limit');

        return $response->rateLimited() || $told;
    }

    /**
     * What `response`'s body says of the refusal, where it says anything: its `message`, or else its
     * `error`, as GitLab names an OAuth refusal; a message that is not a text, such as GitLab's
     * fields and what is wrong with each, written as its JSON. At most {@see Answer::MOST_SAID}
     * characters of it are kept, withheld before they are cut.
     */
    private static function said(#[SensitiveParameter] Response $response): ?string
    {
        $body = $response->body();
        if ($body === null) {
            return null;
        }
        try {
            $members = Read::members(Read::root($body), ['message', 'error']);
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
        $text = Withholder::standard()->excerpt($text, self::MOST_SAID);

        return preg_match('/\P{White_Space}/u', $text) === 0 ? null : $text;
    }
}
