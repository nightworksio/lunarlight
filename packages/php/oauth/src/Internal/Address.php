<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\Plain;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use SensitiveParameter;

/**
 * Whether a URL is one a credential may be sent to.
 *
 * OAuth sends a client's secret, a code and a token to the URLs it names, and asks for TLS on
 * every one (RFC 6749, sections 3.1 and 3.2; RFC 8414, section 2). So a URL here is `https`, or
 * `http` to this machine's own loopback address alone, where a native app or a test listens (RFC
 * 8252, section 7.3), and never one with a login in it. The rule is `lunarlight-http`'s base, read
 * from the text the caller gave, byte by byte, so every language refuses the same URLs.
 *
 * A caller may allow `http` to any host, for a service that is reached over a network it trusts
 * and serves no TLS, such as one on a private network beside it or one a test starts: what
 * crosses it can then be read by whoever is on the way. Nothing else of the rule is lifted.
 *
 * @internal
 */
final class Address
{
    /**
     * `url`, where a credential may be sent to it, over `http` to any host where `anywhere`, and
     * with no query where `pathOnly`, as an issuer has none: a `Base` of `lunarlight-http`, or an
     * endpoint where it may have a query.
     *
     * @throws Failure
     */
    public static function secure(#[SensitiveParameter] string $url, bool $pathOnly, bool $anywhere): string
    {
        $plain = $anywhere ? Plain::Allowed : Plain::Loopback;
        try {
            $pathOnly ? Base::new($url, $plain) : Base::endpoint($url, $plain);
        } catch (BaseError) {
            throw new Failure(Reason::Url);
        }

        return $url;
    }

    /** `base` with `pairs` added to its query, which it keeps. */
    public static function withQuery(#[SensitiveParameter] string $base, #[SensitiveParameter] string $pairs): string
    {
        $at = strpos($base, '?');
        $joint = match (true) {
            $at === false => '?',
            $at + 1 === \strlen($base) => '',
            default => '&',
        };

        return "{$base}{$joint}{$pairs}";
    }
}
