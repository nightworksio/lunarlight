<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Http\Request;
use Lunarlight\OAuth\Internal\Address;
use Lunarlight\OAuth\Internal\Form;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A grant presented at a token endpoint, with the parameters it adds.
 *
 * Each constructor names a grant RFC 6749 or its extensions define; one they do not is
 * {@see Grant::extension()} with its own parameters. Each method answers a new grant, and what
 * is wrong with a value is answered by {@see Grant::request()}, which writes it.
 */
final class Grant
{
    /** The grant a JWT is presented as (RFC 7523, section 2.1). */
    public const string JWT_BEARER = 'urn:ietf:params:oauth:grant-type:jwt-bearer';

    /** The grant one token is exchanged for another by (RFC 8693, section 2.1). */
    public const string TOKEN_EXCHANGE = 'urn:ietf:params:oauth:grant-type:token-exchange';

    private Form $form;

    private ?Exchange $exchange = null;

    private Form $added;

    private bool $anywhere = false;

    private ?Failure $failed = null;

    /** @param list<array{string, string|Secret}> $fields */
    private function __construct(string $type, #[SensitiveParameter] array $fields)
    {
        $this->form = new Form();
        $this->added = new Form();
        $this->failed = self::tried(function () use ($type, $fields): void {
            $this->form->add('grant_type', $type);
            foreach ($fields as [$name, $value]) {
                $this->form->add($name, $value);
            }
        });
    }

    /** The client credentials grant: a token for the client itself (RFC 6749, section 4.4). */
    public static function clientCredentials(): self
    {
        return new self('client_credentials', []);
    }

    /** A refresh token, for a new access token (RFC 6749, section 6). */
    public static function refresh(Secret $token): self
    {
        return new self('refresh_token', [['refresh_token', $token]]);
    }

    /**
     * A JWT presented as the grant itself (RFC 7523, section 2.1), such as a service account's
     * signed {@see Assertion}.
     */
    public static function jwtBearer(Secret $assertion): self
    {
        return new self(self::JWT_BEARER, [['assertion', $assertion]]);
    }

    /**
     * The code a browser came back with (RFC 6749, section 4.1.3), with the `redirect_uri` the
     * authorization request sent, where it sent one, and the verifier whose challenge it sent
     * (RFC 7636, section 4.5).
     */
    public static function authorizationCode(
        Secret $code,
        #[SensitiveParameter]
        ?string $redirectUri = null,
        ?Verifier $verifier = null,
    ): self {
        $fields = [['code', $code]];
        if ($redirectUri !== null) {
            $fields[] = ['redirect_uri', $redirectUri];
        }
        if ($verifier !== null) {
            $fields[] = ['code_verifier', $verifier->secret()];
        }

        return new self('authorization_code', $fields);
    }

    /** A token exchange (RFC 8693, section 2.1). */
    public static function tokenExchange(Exchange $exchange): self
    {
        $grant = new self(self::TOKEN_EXCHANGE, []);
        $grant->exchange = $exchange;

        return $grant;
    }

    /**
     * A grant of a type no constructor here names, such as a device code (RFC 8628), its
     * parameters added with {@see Grant::with()}.
     */
    public static function extension(string $type): self
    {
        return new self($type, []);
    }

    /**
     * It, asking for a token for the resource `uri`; a token exchange may name several
     * (RFC 8693, section 2.1; RFC 8707).
     */
    public function resource(#[SensitiveParameter] string $uri): self
    {
        return $this->changed(static fn(self $grant) => $grant->added->again('resource', $uri));
    }

    /** It, asking for a token for `audience`; a token exchange may name several (RFC 8693, section 2.1). */
    public function audience(string $audience): self
    {
        return $this->changed(static fn(self $grant) => $grant->added->again('audience', $audience));
    }

    /** It, asking for `scope`: the scopes, joined by spaces. */
    public function scope(#[SensitiveParameter] string $scope): self
    {
        return $this->changed(static fn(self $grant) => $grant->added->add('scope', $scope));
    }

    /** It, asking for a token of `type` (RFC 8693, section 2.1). */
    public function requestedTokenType(string $type): self
    {
        return $this->changed(static fn(self $grant) => $grant->added->add('requested_token_type', $type));
    }

    /** It, with the parameter `name` set to `value`: one a service asks for that OAuth does not define. */
    public function with(string $name, #[SensitiveParameter] string $value): self
    {
        return $this->changed(static fn(self $grant) => $grant->added->add($name, $value));
    }

    /** It, with the parameter `name` set to the credential `value`, which is shown nowhere. */
    public function withSecret(string $name, Secret $value): self
    {
        return $this->changed(static fn(self $grant) => $grant->added->add($name, $value));
    }

    /**
     * It, written for a token endpoint that may be plain `http` to any host, and not to this
     * machine's alone.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     */
    public function allowingHttp(): self
    {
        $grant = clone $this;
        $grant->anywhere = true;

        return $grant;
    }

    /**
     * The request that presents it at the token endpoint `endpoint` as `client`.
     *
     * It is a `POST` of a form, which carries credentials and so is a {@see Secret}. It asks for
     * JSON and reads at most {@see Token::MOST_ANSWER_BYTES} of the answer, which
     * {@see Token::read()} reads. It says nothing of who sends it: a service that asks for a
     * `User-Agent` is given the caller's.
     *
     * @throws Failure {@see Reason::Url} where `endpoint` is not one a credential may be sent to,
     *                 plain `http` elsewhere than this machine among them unless
     *                 {@see Grant::allowingHttp()} allows it, and {@see Reason::Setting} where a
     *                 value is empty or a parameter is named twice, its own and the client's together
     */
    public function request(#[SensitiveParameter] string $endpoint, Client $client): Request
    {
        $endpoint = Address::secure($endpoint, false, $this->anywhere);
        if ($this->failed !== null) {
            throw $this->failed;
        }
        $form = clone $this->form;
        $form->then($this->added);
        if ($this->exchange !== null) {
            $form->then($this->exchange->form());
        }
        $form->then($client->form());
        $headers = [
            ['Content-Type', SecretText::of('application/x-www-form-urlencoded')],
            ['Accept', SecretText::of('application/json')],
        ];
        $authorization = $client->authorization();
        if ($authorization !== null) {
            $headers[] = ['Authorization', $authorization];
        }

        return new Request('POST', $endpoint, $headers, Secret::of($form->written()), Token::MOST_ANSWER_BYTES);
    }

    public function __clone()
    {
        $this->form = clone $this->form;
        $this->added = clone $this->added;
    }

    /** @param callable(self): void $change */
    private function changed(callable $change): self
    {
        $grant = clone $this;
        $grant->failed ??= self::tried(static fn() => $change($grant));

        return $grant;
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
