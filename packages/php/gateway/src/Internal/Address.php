<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Text;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Kind;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\Url;
use SensitiveParameter;
use ValueError;

/**
 * The host names a session may connect under, and the addresses it connects to.
 *
 * @internal
 */
final class Address
{
    /**
     * `names`, each a host name as RFC 1123 writes one, in the form a host is compared in: in lower
     * case, without its root's dot.
     *
     * A name in another script is written in its ASCII form, its IDNA A-labels, as the Rust crate
     * `lunarlight-http` takes it.
     *
     * @param list<string> $names
     *
     * @return list<string>
     *
     * @throws ValueError naming the first that is none
     */
    public static function hostNames(#[SensitiveParameter] array $names): array
    {
        return Lists::map(static function (string $name): string {
            try {
                return HostName::of($name)->folded();
            } catch (HostNameError) {
                throw new ValueError(Text::debugQuoted($name) . ' is not a host name');
            }
        }, $names);
    }

    /**
     * `text`, where it is a `wss` URL with a host and no login before it.
     *
     * @throws GatewayError {@see Kind::BadUrl} where it is not
     */
    public static function wss(#[SensitiveParameter] string $text): Url
    {
        return self::read($text) ?? throw new GatewayError(Kind::BadUrl);
    }

    /**
     * `text`, read as a WebSocket client reads it, where it is a `wss` URL with a host and no login
     * before it: null where it is not. A login would be sent on as a credential of its own.
     */
    public static function read(#[SensitiveParameter] string $text): ?Url
    {
        $url = Url::parse($text);

        return $url !== null && $url->scheme() === 'wss' && !$url->hasLogin() ? $url : null;
    }

    /**
     * Whether `url` is on a host that is one of `domains`, each in the form a host is compared in,
     * or under one: a name, not an address, whose last labels are the domain's.
     *
     * A platform names where the next connection opens, and a session sends its token there. So a
     * frame that names a host elsewhere is not followed: the platform's own word is no proof that
     * the frame came from it.
     *
     * @param list<string> $domains
     */
    public static function under(Url $url, #[SensitiveParameter] array $domains): bool
    {
        // An address is never one of them: an IPv4 address ends in a number, which a host name never
        // does, and an IPv6 address is written in brackets.
        $host = rtrim($url->host(), '.');

        return Lists::any(
            $domains,
            static fn(
                #[SensitiveParameter]
                string $domain,
            ): bool => $host === $domain || str_ends_with($host, ".{$domain}"),
        );
    }
}
