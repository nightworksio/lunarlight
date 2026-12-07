<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use SensitiveParameter;

/**
 * Whether a URL is one a credential may be sent to.
 *
 * OAuth sends a client's secret, a code and a token to the URLs it names, and asks for TLS on
 * every one (RFC 6749, sections 3.1 and 3.2; RFC 8414, section 2). So a URL here is `https`, or
 * `http` to this machine's own loopback address alone, where a native app or a test listens (RFC
 * 8252, section 7.3), and never one with a login in it. The rule is read from the text the caller
 * gave, byte by byte, so every language refuses the same URLs.
 *
 * A caller may allow `http` to any host, for a service that is reached over a network it trusts
 * and serves no TLS, such as one on a private network beside it or one a test starts: what
 * crosses it can then be read by whoever is on the way. Nothing else of the rule is lifted.
 *
 * @internal
 */
final class Address
{
    /** The hosts `http` may be used for: this machine's own. */
    private const array LOOPBACK = ['localhost', '127.0.0.1', '[::1]'];

    /**
     * `url`, where a credential may be sent to it, over `http` to any host where `anywhere`, and
     * with no query where `pathOnly`, as an issuer has none.
     *
     * @throws Failure
     */
    public static function secure(#[SensitiveParameter] string $url, bool $pathOnly, bool $anywhere): string
    {
        $refused = new Failure(Reason::Url);
        if (preg_match('/^[\x21-\x7e]*$/D', $url) !== 1 || str_contains($url, '#')) {
            throw $refused;
        }
        if ($pathOnly && str_contains($url, '?')) {
            throw $refused;
        }
        if (str_starts_with($url, 'https://')) {
            [$plain, $rest] = [false, substr($url, 8)];
        } elseif (str_starts_with($url, 'http://')) {
            [$plain, $rest] = [true, substr($url, 7)];
        } else {
            throw $refused;
        }
        $authority = substr($rest, 0, strcspn($rest, '/?'));
        $host = str_contains($authority, '@') ? null : self::host($authority);
        if ($host === null) {
            throw $refused;
        }
        if ($plain && !$anywhere && !\in_array(strtolower($host), self::LOOPBACK, true)) {
            throw $refused;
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

    /** The host of `authority`, without its port, where it has one and any port is digits. */
    private static function host(#[SensitiveParameter] string $authority): ?string
    {
        if (str_starts_with($authority, '[')) {
            $end = strpos($authority, ']');
            if ($end === false) {
                return null;
            }
            $host = substr($authority, 0, $end + 1);
            $after = substr($authority, $end + 1);
            if ($after !== '' && !str_starts_with($after, ':')) {
                return null;
            }
            $port = $after === '' ? null : substr($after, 1);
        } else {
            $at = strpos($authority, ':');
            $host = $at === false ? $authority : substr($authority, 0, $at);
            $port = $at === false ? null : substr($authority, $at + 1);
        }
        $digits = $port === null || preg_match('/^[0-9]+$/D', $port) === 1;

        return $host !== '' && $host !== '[]' && $digits ? $host : null;
    }
}
