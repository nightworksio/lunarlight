<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Http\Request;
use Lunarlight\OAuth\Internal\Address;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/** Where the metadata of an issuer is published. */
enum WellKnown: string
{
    /**
     * OpenID Connect Discovery 1.0, section 4: `/.well-known/openid-configuration` after the
     * issuer, its path included.
     */
    case OpenIdConfiguration = 'openid-configuration';

    /** RFC 8414, section 3.1: `/.well-known/oauth-authorization-server` between the issuer's host and its path. */
    case OAuthAuthorizationServer = 'oauth-authorization-server';

    /**
     * The URL of the metadata of `issuer`, which loses a `/` at its end first.
     *
     * @throws Failure {@see Reason::Url} where `issuer` is not one a credential may be sent to, or
     *                 has a query or a fragment, which an issuer never has (RFC 8414, section 2)
     */
    public function url(#[SensitiveParameter] string $issuer): string
    {
        return $this->urlOver($issuer, false);
    }

    /**
     * The same, for an issuer that may be plain `http` to any host, and not to this machine's
     * alone: the issuer of a service whose {@see Metadata} is read with
     * {@see Metadata::readAllowingHttp()}.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     *
     * @throws Failure as {@see WellKnown::url()} says, but for plain `http`
     */
    public function urlAllowingHttp(#[SensitiveParameter] string $issuer): string
    {
        return $this->urlOver($issuer, true);
    }

    /**
     * The request for the metadata of `issuer`: a `GET` of {@see WellKnown::url()} that asks for
     * JSON and reads at most {@see Token::MOST_ANSWER_BYTES} of the answer.
     *
     * @throws Failure as {@see WellKnown::url()} says
     */
    public function request(#[SensitiveParameter] string $issuer): Request
    {
        return self::fetching($this->url($issuer));
    }

    /**
     * The request for the metadata of `issuer`, which may be plain `http` to any host, as
     * {@see WellKnown::request()} writes it.
     *
     * @throws Failure as {@see WellKnown::urlAllowingHttp()} says
     */
    public function requestAllowingHttp(#[SensitiveParameter] string $issuer): Request
    {
        return self::fetching($this->urlAllowingHttp($issuer));
    }

    /** @throws Failure */
    private function urlOver(#[SensitiveParameter] string $issuer, bool $anywhere): string
    {
        $issuer = Address::secure($issuer, true, $anywhere);
        $trimmed = str_ends_with($issuer, '/') ? substr($issuer, 0, -1) : $issuer;
        if ($this === self::OpenIdConfiguration) {
            return "{$trimmed}/.well-known/openid-configuration";
        }
        // A secure URL opens with its scheme and `://`.
        $path = strpos($trimmed, '/', (int) strpos($trimmed, '://') + 3);
        $path = $path === false ? \strlen($trimmed) : $path;

        return substr($trimmed, 0, $path) . '/.well-known/oauth-authorization-server' . substr($trimmed, $path);
    }

    private static function fetching(#[SensitiveParameter] string $url): Request
    {
        return new Request(
            'GET',
            $url,
            [['Accept', SecretText::of('application/json')]],
            mostBytes: Token::MOST_ANSWER_BYTES,
        );
    }
}
