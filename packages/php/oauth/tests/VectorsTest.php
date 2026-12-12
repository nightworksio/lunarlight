<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\Assertion;
use Lunarlight\OAuth\Authorization;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Exchange;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\JwkSigner;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\State;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\Vendors\Google;
use Lunarlight\OAuth\Vendors\Microsoft;
use Lunarlight\OAuth\Vendors\Microsoft\Cloud;
use Lunarlight\OAuth\Vendors\Microsoft\Tenant;
use Lunarlight\OAuth\Verifier;
use Lunarlight\OAuth\WellKnown;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector of `vectors/oauth/`, answered as the Rust crate's `tests/vectors.rs` describes them:
 * the first directory of a case says what it does.
 *
 * The options a caller names are passed over: a request's order, its encoding of RFC 3986's
 * unreserved characters, its bound and its agent, each given once or again, a request previewed
 * with its credentials left empty, a token held until an instant, and an assertion's claims in an
 * order. This package's own code has none of them, and the extension carries no `oauth`, so no PHP
 * engine answers them.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'oauth';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'assertion/order/', 'held/until/', 'preview/', 'request/again/', 'request/agent/',
        'request/bound/', 'request/order/', 'request/unreserved/',
    ];

    /** @var array<string, string> the directory each kind of case is in, and how it is answered */
    private const array KINDS = [
        'request/' => 'request', 'token/' => 'token', 'refusal/' => 'refusal', 'held/' => 'held',
        'assertion/' => 'assertion', 'pkce/' => 'pkce', 'authorization/' => 'authorization',
        'callback/' => 'returned', 'discovery/url/' => 'discoveryUrl', 'discovery/read/' => 'discoveryRead',
        'vendors/microsoft/endpoints/' => 'endpoints', 'vendors/microsoft/tenant/' => 'tenant',
        'vendors/microsoft/scope/' => 'scope', 'vendors/google/table/' => 'google',
        'vendors/google/audience/' => 'audience',
    ];

    private string $case = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = $path;
        parent::testTheVectorIsAnswered($path);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        foreach (self::KINDS as $directory => $answer) {
            if (str_contains($this->case, "/vectors/oauth/{$directory}")) {
                try {
                    return ['ok' => $this->answered($answer, $input)];
                } catch (Failure $failed) {
                    return ['error' => $failed->kind];
                }
            }
        }
        throw new RuntimeException("no kind of case {$this->case}");
    }

    private function answered(string $kind, Input $input): mixed
    {
        return match ($kind) {
            'request' => $this->request($input),
            'token' => $this->token($input),
            'refusal' => $this->refusal($input),
            'held' => $this->held($input),
            'assertion' => $this->assertion($input),
            'pkce' => $this->pkce($input),
            'authorization' => $this->authorization($input),
            'returned' => $this->returned($input),
            'discoveryUrl' => $this->discoveryUrl($input),
            'discoveryRead' => $this->discoveryRead($input),
            'endpoints' => $this->endpoints($input),
            'tenant' => $this->tenant($input),
            'scope' => $this->scope($input),
            'google' => $this->google(),
            default => $this->audience($input),
        };
    }

    /**
     * `list`, a list of texts.
     *
     * @return list<string>
     */
    private static function texts(mixed $list): array
    {
        self::assertIsArray($list);

        return array_map(static function (mixed $item): string {
            self::assertIsString($item);

            return $item;
        }, array_values($list));
    }

    /** @return array<string, mixed> */
    private function request(Input $input): array
    {
        $grant = self::grant($input->object('grant'));
        if (self::allowingHttp($input)) {
            $grant = $grant->allowingHttp();
        }
        foreach ($input->list('params') as $param) {
            $param = self::texts($param);
            $value = $param[1] ?? '';
            $grant = match ($param[0] ?? '') {
                'scope' => $grant->scope($value),
                'resource' => $grant->resource($value),
                'audience' => $grant->audience($value),
                'requested_token_type' => $grant->requestedTokenType($value),
                'with' => $grant->with($value, $param[2] ?? ''),
                default => throw new RuntimeException('no parameter'),
            };
        }
        $request = $grant->request($input->text('endpoint'), self::client($input->object('client')));

        return [
            'method' => $request->method,
            'url' => $request->url->expose(),
            'headers' => array_map(
                static fn(array $header): array => [$header[0], $header[1]->expose()],
                $request->headers,
            ),
            'body' => $request->exposedBody(),
        ];
    }

    private static function client(Input $input): Client
    {
        return match ($input->text('proof')) {
            'public' => Client::public($input->text('id')),
            'unnamed' => Client::unnamed(),
            'basic' => Client::basic($input->text('id'), Secret::of($input->text('secret'))),
            'post' => Client::post($input->text('id'), Secret::of($input->text('secret'))),
            default => Client::assertion($input->maybe('id'), Secret::of($input->text('assertion'))),
        };
    }

    private static function grant(Input $input): Grant
    {
        return match ($input->text('type')) {
            'client_credentials' => Grant::clientCredentials(),
            'refresh_token' => Grant::refresh(Secret::of($input->text('refresh_token'))),
            'jwt_bearer' => Grant::jwtBearer(Secret::of($input->text('assertion'))),
            'authorization_code' => Grant::authorizationCode(
                Secret::of($input->text('code')),
                $input->maybe('redirect_uri'),
                $input->has('code_verifier') ? Verifier::of(Secret::of($input->text('code_verifier'))) : null,
            ),
            'token_exchange' => Grant::tokenExchange(self::exchange($input)),
            default => Grant::extension($input->text('grant_type')),
        };
    }

    private static function exchange(Input $input): Exchange
    {
        $exchange = new Exchange(Secret::of($input->text('subject_token')), $input->text('subject_token_type'));

        return $input->has('actor_token')
            ? $exchange->actor(Secret::of($input->text('actor_token')), $input->text('actor_token_type'))
            : $exchange;
    }

    private static function allowingHttp(Input $input): bool
    {
        return $input->any('allowing_http') === true;
    }

    private static function response(Input $input): Response
    {
        $headers = array_map(static function (mixed $pair): array {
            $pair = self::texts($pair);

            return [$pair[0] ?? '', $pair[1] ?? ''];
        }, $input->list('headers'));

        return new Response($input->number('status'), $headers, $input->maybe('body'));
    }

    /** @return array<string, mixed> */
    private function token(Input $input): array
    {
        $token = Token::read(self::response($input));

        return [
            'access_token' => $token->accessToken->expose(),
            'token_type' => $token->tokenType,
            'expires_in' => $token->expiresIn,
            'refresh_token' => $token->refreshToken?->expose(),
            'id_token' => $token->idToken?->expose(),
            'scope' => $token->scope,
            'issued_token_type' => $token->issuedTokenType,
        ];
    }

    /** @return array<string, mixed> */
    private function refusal(Input $input): array
    {
        try {
            Token::read(self::response($input));
        } catch (Failure $failed) {
            return [
                'kind' => $failed->kind,
                'status' => $failed->status,
                'code' => $failed->errorCode,
                'number' => $failed->number,
                'retry_after' => $failed->retryAfter === null ? null : (int) $failed->retryAfter,
            ];
        }
        throw new RuntimeException('a refusal was read as a token');
    }

    /** @return list<bool> */
    private function held(Input $input): array
    {
        $held = new Held(
            $input->has('margin') ? $input->number('margin') : Held::MARGIN,
            $input->has('longest') ? $input->number('longest') : Held::LONGEST,
        );

        return array_map(static function (Input $step) use ($held): bool {
            $clock = new StoppedClock(new DateTimeImmutable($step->text('at')));
            if (!$step->has('keep')) {
                $step->any('current');

                return $held->current($clock) !== null;
            }
            $lasts = $step->any('keep');
            $body = '{"access_token":"t"' . (\is_int($lasts) ? ",\"expires_in\":{$lasts}" : '') . '}';

            return $held->keep(Token::read(new Response(200, [], $body)), $clock);
        }, $input->objects('steps'));
    }

    /** @return array<string, string> */
    private function assertion(Input $input): array
    {
        $assertion = Assertion::of(
            $input->text('issuer'),
            $input->text('subject'),
            $input->text('audience'),
            new DateTimeImmutable($input->text('issued')),
            $input->number('lasts'),
        );
        if ($input->has('id')) {
            $assertion = $assertion->id($input->text('id'));
        }
        if ($input->has('key_id')) {
            $assertion = $assertion->keyId($input->text('key_id'));
        }
        foreach ($input->list('claims') as $claim) {
            $claim = self::texts($claim);
            $assertion = $assertion->claim($claim[0] ?? '', $claim[1] ?? '');
        }
        $algorithm = Algorithm::fromJws($input->text('algorithm'))
            ?? throw new LogicException('the vector names no algorithm');
        $answer = ['signing_input' => $assertion->signingInput($algorithm)];
        $key = $input->any('key');
        if ($key === null) {
            return $answer;
        }
        $signer = JwkSigner::of(Secret::of(json_encode($key, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)));

        return [...$answer, 'assertion' => $assertion->sign($signer, $algorithm)->expose()];
    }

    /** @return array<string, string> */
    private function pkce(Input $input): array
    {
        if ($input->has('bytes')) {
            $bytes = array_map(static function (mixed $byte): string {
                self::assertIsInt($byte);

                return \chr($byte);
            }, $input->list('bytes'));
            $verifier = Verifier::fromBytes(implode('', $bytes));
        } else {
            $verifier = Verifier::of(Secret::of($input->text('verifier')));
        }

        return ['verifier' => $verifier->secret()->expose(), 'challenge' => $verifier->challenge()];
    }

    private function authorization(Input $input): string
    {
        $verifier = Verifier::of(Secret::of($input->text('verifier')));
        $authorization = Authorization::of($input->text('client_id'), self::state($input), $verifier);
        if ($input->has('redirect_uri')) {
            $authorization = $authorization->redirectUri($input->text('redirect_uri'));
        }
        if ($input->has('scope')) {
            $authorization = $authorization->scope($input->text('scope'));
        }
        foreach ($input->list('with') as $pair) {
            $pair = self::texts($pair);
            $authorization = $authorization->with($pair[0] ?? '', $pair[1] ?? '');
        }
        if (self::allowingHttp($input)) {
            $authorization = $authorization->allowingHttp();
        }

        return $authorization->url($input->text('endpoint'))->expose();
    }

    private static function state(Input $input): State
    {
        return State::of(Secret::of($input->text('state')));
    }

    private function returned(Input $input): string
    {
        return Authorization::callback($input->text('url'), self::state($input), $input->maybe('issuer'))->expose();
    }

    private function discoveryUrl(Input $input): string
    {
        $wellKnown = WellKnown::from($input->text('well_known'));

        return self::allowingHttp($input)
            ? $wellKnown->urlAllowingHttp($input->text('issuer'))
            : $wellKnown->url($input->text('issuer'));
    }

    /** @return array<string, mixed> */
    private function discoveryRead(Input $input): array
    {
        $response = new Response($input->number('status'), [], $input->maybe('body'));
        $metadata = self::allowingHttp($input)
            ? Metadata::readAllowingHttp($response, $input->text('issuer'))
            : Metadata::read($response, $input->text('issuer'));
        $endpoints = [];
        foreach (Metadata::ENDPOINTS as $name) {
            $endpoints[$name] = $metadata->endpoint($name);
        }
        $supported = [];
        foreach (Metadata::LISTS as $name) {
            $supported[$name] = $metadata->supported($name);
        }

        return [
            'issuer' => $metadata->issuer,
            'endpoints' => (object) array_filter($endpoints, static fn(?string $url): bool => $url !== null),
            'supported' => (object) array_filter($supported, static fn(?array $list): bool => $list !== null),
            'pkce' => $metadata->pkce(),
            'iss_parameter' => $metadata->issParameter,
        ];
    }

    /** @return array<string, ?string> */
    private function endpoints(Input $input): array
    {
        $cloud = Cloud::from($input->text('cloud'));
        $tenant = Tenant::of($input->text('tenant'));

        return [
            'login' => $cloud->login(),
            'graph' => $cloud->graph(),
            'federation_audience' => $cloud->federationAudience(),
            'token' => $cloud->tokenUrl($tenant),
            'authorize' => $cloud->authorizeUrl($tenant),
            'openid_configuration' => $cloud->openidConfiguration($tenant),
            'issuer' => $cloud->issuer($tenant),
        ];
    }

    /** @return array{kind: string, one: bool} */
    private function tenant(Input $input): array
    {
        $tenant = Tenant::of($input->text('tenant'));

        return ['kind' => $tenant->kind->value, 'one' => $tenant->isOne()];
    }

    private function scope(Input $input): string
    {
        return Microsoft::defaultScope($input->text('resource'));
    }

    /** @return array<string, mixed> */
    private function google(): array
    {
        return [
            'token_url' => Google::TOKEN_URL,
            'issuer' => Google::ISSUER,
            'id_token_issuers' => Google::ID_TOKEN_ISSUERS,
            'lifetime' => Google::LIFETIME,
            'sts_token_url' => Google::STS_TOKEN_URL,
            'openid_configuration' => WellKnown::OpenIdConfiguration->url(Google::ISSUER),
        ];
    }

    private function audience(Input $input): string
    {
        return Google::workloadAudience($input->text('provider'));
    }
}
