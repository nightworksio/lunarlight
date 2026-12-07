<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Bytes\Form as Fields;
use Lunarlight\OAuth\Internal\Address;
use Lunarlight\OAuth\Internal\Answer;
use Lunarlight\OAuth\Internal\Form;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * The authorization code (RFC 6749, section 4.1; RFC 7636): what a browser is sent to the
 * authorization endpoint with, and, in {@see Authorization::callback()}, the code it comes back
 * with.
 *
 * Its parameters are written in one order: `response_type`, `client_id`, `state`,
 * `redirect_uri`, `scope`, `code_challenge` and `code_challenge_method`, then those added with
 * {@see Authorization::with()}. Each method answers a new request.
 */
final class Authorization
{
    private Form $form;

    private Form $added;

    private bool $anywhere = false;

    private ?Failure $failed = null;

    private function __construct()
    {
        $this->form = new Form();
        $this->added = new Form();
    }

    /**
     * A request for a code for the client `clientId`, sending `state` and the challenge of
     * `verifier`. Each is what keeps the code to the browser that asked for it, so neither is
     * left out.
     */
    public static function of(#[SensitiveParameter] string $clientId, State $state, Verifier $verifier): self
    {
        return new self()->changed(static function (self $request) use ($clientId, $state, $verifier): void {
            $request->form->add('response_type', 'code');
            $request->form->add('client_id', $clientId);
            $request->form->add('state', $state->secret());
            $request->added->add('code_challenge', $verifier->challenge());
            $request->added->add('code_challenge_method', 'S256');
        });
    }

    /**
     * It, naming `uri` as where the browser comes back to. It is sent again with the code, as
     * {@see Grant::authorizationCode()} sends it.
     */
    public function redirectUri(#[SensitiveParameter] string $uri): self
    {
        $changed = $this->changed(static fn(self $request) => $request->form->add('redirect_uri', $uri));
        if (str_contains($uri, '#')) {
            $changed->failed = new Failure(Reason::Setting);
        }

        return $changed;
    }

    /** It, asking for `scope`: the scopes, joined by spaces. */
    public function scope(#[SensitiveParameter] string $scope): self
    {
        return $this->changed(static fn(self $request) => $request->form->add('scope', $scope));
    }

    /** It, with the parameter `name` set to `value`: OpenID Connect's `nonce`, or one a service asks for. */
    public function with(string $name, #[SensitiveParameter] string $value): self
    {
        return $this->changed(static fn(self $request) => $request->added->add($name, $value));
    }

    /**
     * It, written for an authorization endpoint that may be plain `http` to any host, and not to
     * this machine's alone.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     */
    public function allowingHttp(): self
    {
        $request = clone $this;
        $request->anywhere = true;

        return $request;
    }

    /**
     * The URL of the authorization endpoint `endpoint` with its parameters, after any query it has
     * (RFC 6749, section 3.1). It holds the state, and is handed to the browser alone.
     *
     * @throws Failure {@see Reason::Url} where `endpoint` is not one a credential may be sent to,
     *                 plain `http` elsewhere than this machine among them unless
     *                 {@see Authorization::allowingHttp()} allows it, and {@see Reason::Setting}
     *                 where a value is empty, a parameter is named twice, or the redirect URI has a
     *                 fragment, which RFC 6749 refuses in section 3.1.2
     */
    public function url(#[SensitiveParameter] string $endpoint): Secret
    {
        $endpoint = Address::secure($endpoint, false, $this->anywhere);
        if ($this->failed !== null) {
            throw $this->failed;
        }
        $form = clone $this->form;
        $form->then($this->added);

        return Secret::of(Address::withQuery($endpoint, $form->written()));
    }

    /**
     * The code a browser came back with to `url`, the redirect URI with its query, checked against
     * the `state` it was sent with and, where the service names itself in its answer, `issuer`
     * (RFC 9207).
     *
     * `url` is the whole URL, or the path and query the request names: what follows its first
     * `?`, up to a `#`, is read as the answer's parameters.
     *
     * @throws Failure {@see Reason::State} where it holds no state or another; {@see Reason::Issuer}
     *                 where `issuer` is given and the answer names no issuer or another;
     *                 {@see Reason::Refused} where it holds an `error`, named by it where it is a
     *                 code; and {@see Reason::Malformed} where a parameter is named twice or there
     *                 is no code
     */
    public static function callback(#[SensitiveParameter] string $url, State $state, ?string $issuer = null): Secret
    {
        $at = strpos($url, '?');
        $query = $at === false ? '' : explode('#', substr($url, $at + 1), 2)[0];
        $found = [];
        foreach (Fields::fields($query) as [$name, $value]) {
            if (\array_key_exists($name, $found)) {
                throw new Failure(Reason::Malformed);
            }
            $found[$name] = $value;
        }
        if (!isset($found['state']) || !$state->is($found['state'])) {
            throw new Failure(Reason::State);
        }
        if ($issuer !== null && ($found['iss'] ?? null) !== $issuer) {
            throw new Failure(Reason::Issuer);
        }
        if (isset($found['error'])) {
            throw new Failure(Reason::Refused, errorCode: Answer::isCode($found['error']) ? $found['error'] : null);
        }
        $code = $found['code'] ?? '';

        return $code !== '' ? Secret::named('code', $code) : throw new Failure(Reason::Malformed);
    }

    public function __clone()
    {
        $this->form = clone $this->form;
        $this->added = clone $this->added;
    }

    /** @param callable(self): void $change */
    private function changed(callable $change): self
    {
        $request = clone $this;
        $request->failed ??= self::tried(static fn() => $change($request));

        return $request;
    }

    /** @param callable(): void $adding */
    private static function tried(callable $adding): ?Failure
    {
        try {
            $adding();
        } catch (Failure $failed) {
            return $failed;
        }

        return null;
    }
}
