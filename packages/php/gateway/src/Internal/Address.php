<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use Lunarlight\Bytes\Text;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Kind;
use SensitiveParameter;
use ValueError;

/**
 * The host names a session may connect under, and the addresses it connects to.
 *
 * @internal
 */
final class Address
{
    /** The most bytes of a host name, its root's dot left out (RFC 1035, section 2.3.4). */
    private const int MOST_NAME = 253;

    /** A label of a host name: letters, digits and hyphens, neither first nor last a hyphen. */
    private const string LABEL = '/^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/D';

    /** A last label a URL parser reads as a number: all digits, or `0x` and hexadecimal digits. */
    private const string NUMERIC = '/^(?:[0-9]*|0[xX][0-9a-fA-F]*)$/D';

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
    public static function hostNames(array $names): array
    {
        return array_map(static function (string $name): string {
            $unrooted = str_ends_with($name, '.') ? substr($name, 0, -1) : $name;
            $labels = explode('.', $unrooted);
            if (\strlen($unrooted) > self::MOST_NAME
                || !array_all($labels, static fn(string $label): bool => preg_match(self::LABEL, $label) === 1)
                || preg_match(self::NUMERIC, $labels[\count($labels) - 1]) === 1) {
                throw new ValueError(Text::debugQuoted($name) . ' is not a host name');
            }

            return strtolower($unrooted);
        }, array_values($names));
    }

    /**
     * `text`, where it is a `wss` URL with a host and no login before it.
     *
     * @throws GatewayError {@see Kind::BadUrl} where it is not
     */
    public static function wss(#[SensitiveParameter] string $text): Url
    {
        return Url::wss($text) ?? throw new GatewayError(Kind::BadUrl);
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
        if (!$url->named) {
            return false;
        }
        $host = rtrim($url->host, '.');

        return array_any($domains, static function (string $domain) use ($host): bool {
            $name = rtrim($domain, '.');

            return $host === $name || str_ends_with($host, ".{$name}");
        });
    }
}
