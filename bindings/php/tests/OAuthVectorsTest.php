<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Limits;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\AccessToken;
use Lunarlight\OAuth\AccessTokens;
use Lunarlight\OAuth\Assertion;
use Lunarlight\OAuth\Authorization;
use Lunarlight\OAuth\BearerChallenge;
use Lunarlight\OAuth\BearerFault;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Device;
use Lunarlight\OAuth\DeviceAuthorization;
use Lunarlight\OAuth\Encoding;
use Lunarlight\OAuth\Exchange;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\Introspector;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\OAuthError;
use Lunarlight\OAuth\Polling;
use Lunarlight\OAuth\Preview;
use Lunarlight\OAuth\ProtectedResource;
use Lunarlight\OAuth\ProviderKeys;
use Lunarlight\OAuth\Refused;
use Lunarlight\OAuth\Revocation;
use Lunarlight\OAuth\State;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\TokenForm;
use Lunarlight\OAuth\Vendors;
use Lunarlight\OAuth\Verifier;
use Lunarlight\OAuth\WellKnown;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Scripted;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Every vector of `vectors/oauth/`, answered by the extension's classes as the crate's own runner
 * answers it: the requests a client writes and how their answers are read, a held token, a
 * provider's keys, an assertion, PKCE, a browser's authorization, discovery, a device, a
 * revocation, an API's checks of the tokens it is handed, its metadata and its challenge, and the
 * services under `Vendors\`. The shapes are written at the head of
 * `crates/lunarlight-oauth/tests/vectors.rs` and of its `vectors/guarding.rs`.
 *
 * Every field of a case is read before anything is made of them, as a refusal ends the case. Where
 * a provider or an issuer is asked, it is asked through a {@see Scripted} client: what a vector
 * does not script is refused by a throw, as a request nothing answered, and an answer that is
 * `null` is refused the same way, as one that timed out.
 */
final class OAuthVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'oauth';

    /** Where the opaque tokens of `introspection/check/` are asked after. */
    private const string INTROSPECTED = 'https://id.example/introspect';

    /** The issuer of a provider's keys in `keys/`. */
    private const string ISSUER = 'https://id.example';

    /** The endpoints `discovery/read/` names where a case names none of its own. */
    private const array ENDPOINTS = [
        'authorization_endpoint', 'token_endpoint', 'userinfo_endpoint', 'jwks_uri', 'registration_endpoint',
        'revocation_endpoint', 'introspection_endpoint', 'device_authorization_endpoint', 'end_session_endpoint',
    ];

    /** The lists `discovery/read/` names. */
    private const array LISTS = [
        'scopes_supported', 'response_types_supported', 'grant_types_supported', 'code_challenge_methods_supported',
        'token_endpoint_auth_methods_supported', 'token_endpoint_auth_signing_alg_values_supported',
        'id_token_signing_alg_values_supported', 'subject_types_supported', 'claims_supported',
    ];

    /** The cases the crate's runner names a refusal of by its kind alone. */
    private const array NAMED = ['refusal', 'held', 'assertion', 'pkce', 'callback'];

    /** The case being answered, below `vectors/oauth/` and without `.json`. */
    private string $case = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/' . self::COMPONENT) . '/'));
        $this->case = substr($case, 0, -\strlen('.json'));
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $parts = [...explode('/', $this->case), '', '', ''];
        $made = self::made($parts, $input);
        try {
            return ['ok' => $made()];
        } catch (OAuthError $refused) {
            return \in_array($parts[0], self::NAMED, true) ? ['error' => $refused->kind()] : self::refused($refused);
        }
    }

    /**
     * What the case whose directories are `parts` makes of `input`, read whole.
     *
     * @param list<string> $parts
     * @return Closure(): mixed
     */
    private static function made(array $parts, Input $input): Closure
    {
        [$kind, $part] = $parts;

        return match ($kind) {
            'request' => self::request(self::grant($input), $input),
            'preview' => self::preview(self::grant($input), $input),
            'token' => self::token(self::response($input)),
            'refusal' => self::refusal(self::response($input)),
            'held' => self::held($input),
            'keys' => self::keys($input),
            'assertion' => self::assertion($input),
            'pkce' => self::pkce($input),
            'authorization' => self::authorization($input),
            'callback' => self::callback($input),
            'discovery' => $part === 'url' ? self::discoveryUrl($input) : self::discoveryRead($input),
            'device' => match ($part) {
                'read' => self::deviceRead($input),
                'poll' => self::poll($input),
                'request' => self::request(self::deviceAuthorization($input), $input),
                default => self::preview(self::deviceAuthorization($input), $input),
            },
            'revocation' => match ($part) {
                'read' => self::revoked(self::response($input)),
                'request' => self::request(self::revocation($input), $input),
                default => self::preview(self::revocation($input), $input),
            },
            'access' => self::access($input, $part === 'form' ? self::form($input->object('form')) : null),
            'introspection' => $part === 'request' ? self::introspectionRequest($input) : self::introspected($input),
            'resource' => $part === 'write' ? self::resourceWrite($input) : self::resourceRead($input),
            'challenge' => self::challenge($input),
            'vendors' => self::vendors(\array_slice($parts, 1), $input),
            default => throw new RuntimeException("no kind of case {$kind}"),
        };
    }

    /**
     * A refusal as a vector expects it: its kind, the most bytes read of an answer too long, the
     * member of the metadata it is about and what is wrong with a URL, each where it names one.
     *
     * @return array<string, mixed>
     */
    private static function refused(OAuthError $refused): array
    {
        return array_filter([
            'error' => $refused->kind(),
            'most_bytes' => $refused->mostBytes,
            'endpoint' => $refused->endpoint,
            'fault' => $refused->fault?->value,
        ], static fn(mixed $value): bool => $value !== null);
    }

    /**
     * What `made` answers, or what an answer that gave nothing names, as `device/read/` writes it.
     *
     * @param Closure(): array<string, mixed> $made
     * @return array<string, mixed>
     */
    private static function failing(Closure $made): array
    {
        try {
            return $made();
        } catch (OAuthError $error) {
            $most = $error->mostBytes === null ? [] : ['most_bytes' => $error->mostBytes];

            return ['failed' => [...self::named($error), ...$most]];
        }
    }

    /**
     * What a refusal names, as `refusal/` writes it, its wait in seconds.
     *
     * @return array<string, mixed>
     */
    private static function named(OAuthError $error): array
    {
        return [
            'kind' => $error->kind(),
            'status' => $error->status,
            'code' => $error->code,
            'number' => $error->number,
            'retry_after' => $error->retryAfter === null ? null : intdiv($error->retryAfter, 1000),
        ];
    }

    /** The answer `input` gives: its status, headers and body, the body `null` where it was dropped. */
    private static function response(Input $input): Response
    {
        $headers = Headers::received(array_map(self::pair(...), $input->list('headers')));

        return self::answeredWith($input->number('status'), $input->maybe('body'), $headers);
    }

    /** The answer of `status` with `body`, which is `null` where it was dropped for its length. */
    private static function answeredWith(int $status, ?string $body, ?Headers $headers = null): Response
    {
        $headers ??= Headers::received([]);

        return $body === null
            ? new Response($status, $headers, null, Request::MOST)
            : new Response($status, $headers, $body);
    }

    /** @return array{string, string} */
    private static function pair(mixed $pair): array
    {
        return \is_array($pair) && \is_string($pair[0] ?? null) && \is_string($pair[1] ?? null)
            ? [$pair[0], $pair[1]]
            : throw new RuntimeException('a pair is two texts');
    }

    /**
     * The parameters `input` lists, each `[what, value]` or `["with", name, value]`.
     *
     * @return list<array{string, string, string}>
     */
    private static function params(Input $input): array
    {
        return array_map(static function (mixed $param): array {
            \assert(\is_array($param) && \is_string($param[0]) && \is_string($param[1]));

            return [$param[0], $param[1], (string) ($param[2] ?? '')];
        }, $input->list('params'));
    }

    /** The instant `text`, RFC 3339, as a clock that stands still at it. */
    private static function at(string $text): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable($text));
    }

    /**
     * The client the `client` of `input` names, and whether its secret is bound to hosts.
     *
     * @return array{Closure(): Client, bool}
     */
    private static function client(Input $input): array
    {
        $client = $input->object('client');
        [$proof, $id] = [$client->text('proof'), $client->maybe('id')];
        [$secret, $assertion] = [$client->maybe('secret'), $client->maybe('assertion')];
        $onlyTo = $client->has('only_to') ? $client->texts('only_to') : null;
        $made = static function () use ($proof, $id, $secret, $assertion, $onlyTo): Client {
            $bound = Secret::of((string) $secret);
            $bound = $onlyTo === null ? $bound : $bound->onlyTo($onlyTo);

            return match ($proof) {
                'public' => Client::public((string) $id),
                'unnamed' => Client::unnamed(),
                'basic' => Client::basic((string) $id, $bound),
                'post' => Client::post((string) $id, $bound),
                'assertion' => Client::assertion(Secret::of((string) $assertion), $id),
                default => throw new RuntimeException('no such proof'),
            };
        };

        return [$made, $onlyTo !== null];
    }

    /**
     * The grant the `grant` of `input` names, with its parameters and its settings.
     *
     * @return Closure(): Grant
     */
    private static function grant(Input $input): Closure
    {
        $named = $input->object('grant');
        $type = $named->text('type');
        $given = match ($type) {
            'client_credentials' => [],
            'refresh_token' => [$named->text('refresh_token')],
            'jwt_bearer' => [$named->text('assertion')],
            'authorization_code' => [
                $named->text('code'),
                $named->maybe('redirect_uri'),
                $named->maybe('code_verifier'),
            ],
            'token_exchange' => [
                $named->text('subject_token'),
                $named->text('subject_token_type'),
                $named->maybe('actor_token'),
                $named->maybe('actor_token_type'),
            ],
            'device_code' => [$named->text('device_code')],
            'extension' => [$named->text('grant_type')],
            default => throw new RuntimeException('no such grant'),
        };
        [$params, $set] = [self::params($input), self::set($input)];

        return static function () use ($type, $given, $params, $set): Grant {
            $grant = match ($type) {
                'client_credentials' => Grant::clientCredentials(),
                'refresh_token' => Grant::refresh(Secret::of($given[0])),
                'jwt_bearer' => Grant::jwtBearer(Secret::of($given[0])),
                'authorization_code' => Grant::authorizationCode(
                    Secret::of($given[0]),
                    $given[1],
                    $given[2] === null ? null : new Verifier(Secret::of($given[2])),
                ),
                'token_exchange' => Grant::tokenExchange(self::exchange(...$given)),
                'device_code' => Grant::deviceCode(Secret::of($given[0])),
                default => Grant::extension($given[0]),
            };
            foreach ($params as [$what, $value, $with]) {
                $grant = match ($what) {
                    'scope' => $grant->scope($value),
                    'resource' => $grant->resource($value),
                    'audience' => $grant->audience($value),
                    'requested_token_type' => $grant->requestedTokenType($value),
                    'with' => $grant->with($value, $with),
                    default => throw new RuntimeException("no parameter {$what}"),
                };
            }

            return $set($grant);
        };
    }

    /** The token exchange of `subject`, with its actor where it has one. */
    private static function exchange(string $subject, string $type, ?string $actor, ?string $actorType): Exchange
    {
        $exchange = new Exchange(Secret::of($subject), $type);

        return $actor === null ? $exchange : $exchange->actor(Secret::of($actor), (string) $actorType);
    }

    /**
     * What sets a request: `allowing_http` where `input` asks, and every setting of `input`, and
     * of its `again` after them.
     *
     * @return Closure(Grant|DeviceAuthorization|Revocation): (Grant|DeviceAuthorization|Revocation)
     */
    private static function set(Input $input): Closure
    {
        $allowing = self::allowingHttp($input);
        $first = self::settings($input);
        $again = $input->has('again') ? self::settings($input->object('again')) : [];

        return static function (Grant|DeviceAuthorization|Revocation $made) use ($allowing, $first, $again): object {
            $made = $allowing ? $made->allowingHttp() : $made;
            foreach ([...$first, ...$again] as [$setting, $value]) {
                $made = match ($setting) {
                    'order' => $made->order($value),
                    'encoding' => $made->encoding(Encoding::from($value)),
                    'within' => $made->within($value),
                    default => $made->identified($value),
                };
            }

            return $made;
        };
    }

    /**
     * The order, the encoding, the bound and the agent `input` gives, each where it gives one.
     *
     * @return list<array{string, mixed}>
     */
    private static function settings(Input $input): array
    {
        $settings = [];
        if ($input->has('order')) {
            $settings[] = ['order', $input->texts('order')];
        }
        if ($input->has('encoding')) {
            $settings[] = ['encoding', $input->text('encoding')];
        }
        if ($input->has('within')) {
            $settings[] = ['within', $input->number('within')];
        }
        if ($input->has('agent')) {
            $settings[] = ['agent', $input->text('agent')];
        }

        return $settings;
    }

    /** Whether `input` allows plain `http` to any host. */
    private static function allowingHttp(Input $input): bool
    {
        return $input->any('allowing_http') === true;
    }

    /**
     * The request `made` writes to the endpoint `input` names, as a vector writes it.
     *
     * @param Closure(): (Grant|DeviceAuthorization|Revocation) $made
     * @return Closure(): array<string, mixed>
     */
    private static function request(Closure $made, Input $input): Closure
    {
        [$endpoint, [$client, $bound]] = [$input->text('endpoint'), self::client($input)];
        $within = $input->has('within');

        return static fn(): array => self::sent($made()->request($endpoint, $client()), $within, $bound);
    }

    /**
     * The preview `made` writes to the endpoint `input` names, as a vector writes it.
     *
     * @param Closure(): (Grant|DeviceAuthorization|Revocation) $made
     * @return Closure(): array<string, mixed>
     */
    private static function preview(Closure $made, Input $input): Closure
    {
        [$endpoint, [$client]] = [$input->text('endpoint'), self::client($input)];

        return static fn(): array => self::shown($made()->preview($endpoint, $client()));
    }

    /**
     * What `request` is, as a vector writes it: the most bytes of its answer read where `within`
     * narrows them, and why its secret may not be sent where it goes where the secret is `bound`.
     *
     * @return array<string, mixed>
     */
    private static function sent(Request $request, bool $within, bool $bound): array
    {
        $sent = [
            'method' => $request->method->value,
            'url' => $request->url()->expose(),
            'headers' => array_map(
                static fn(array $pair): array => [$pair[0], $pair[1]->expose()],
                $request->headers()->pairs(),
            ),
            'body' => $request->payload()->expose(),
        ];
        if ($within) {
            $sent['most'] = $request->most;
        }
        if ($bound) {
            $misdirected = $request->misdirected();
            $sent['misdirected'] = $misdirected === null
                ? null
                : ['kind' => $misdirected->kind(), 'host' => $misdirected->host];
        }

        return $sent;
    }

    /**
     * What `preview` is, as a vector writes it.
     *
     * @return array<string, mixed>
     */
    private static function shown(Preview $preview): array
    {
        return [
            'method' => $preview->method->value,
            'url' => $preview->url,
            'headers' => $preview->headers,
            'body' => $preview->body,
        ];
    }

    /**
     * The device authorization `input` gives.
     *
     * @return Closure(): DeviceAuthorization
     */
    private static function deviceAuthorization(Input $input): Closure
    {
        [$params, $set] = [self::params($input), self::set($input)];

        return static function () use ($params, $set): DeviceAuthorization {
            $made = new DeviceAuthorization();
            foreach ($params as [$what, $value, $with]) {
                $made = match ($what) {
                    'scope' => $made->scope($value),
                    'with' => $made->with($value, $with),
                    default => throw new RuntimeException("no parameter {$what}"),
                };
            }

            return $set($made);
        };
    }

    /**
     * The revocation `input` gives.
     *
     * @return Closure(): Revocation
     */
    private static function revocation(Input $input): Closure
    {
        [$token, $params, $set] = [$input->text('token'), self::params($input), self::set($input)];

        return static function () use ($token, $params, $set): Revocation {
            $made = new Revocation(Secret::of($token));
            foreach ($params as [$what, $value, $with]) {
                $made = match ($what) {
                    'token_type_hint' => $made->tokenTypeHint($value),
                    'with' => $made->with($value, $with),
                    default => throw new RuntimeException("no parameter {$what}"),
                };
            }

            return $set($made);
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function token(Response $answer): Closure
    {
        return static function () use ($answer): array {
            $token = Token::read($answer);

            return [
                'access_token' => $token->accessToken()->expose(),
                'token_type' => $token->tokenType,
                'expires_in' => $token->expiresIn,
                'refresh_token' => $token->refreshToken()?->expose(),
                'id_token' => $token->idToken()?->expose(),
                'scope' => $token->scope,
                'issued_token_type' => $token->issuedTokenType,
            ];
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function refusal(Response $answer): Closure
    {
        return static function () use ($answer): array {
            try {
                Token::read($answer);
            } catch (OAuthError $error) {
                return self::named($error);
            }
            throw new RuntimeException('a refusal is refused');
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function revoked(Response $answer): Closure
    {
        return static fn(): array => self::failing(static function () use ($answer): array {
            Revocation::read($answer);

            return ['revoked' => true];
        });
    }

    /** @return Closure(): list<bool> */
    private static function held(Input $input): Closure
    {
        $margin = $input->has('margin') ? $input->number('margin') : null;
        $longest = $input->has('longest') ? $input->number('longest') : null;
        $steps = array_map(static function (Input $step): array {
            $at = $step->text('at');
            if ($step->has('keep_until')) {
                return [$at, 'until', $step->text('keep_until')];
            }
            if ($step->has('keep')) {
                return [$at, 'keep', $step->any('keep')];
            }
            // A step that asks is named by `current`, which says nothing more.
            $step->any('current');

            return [$at, 'current', null];
        }, $input->objects('steps'));

        return static function () use ($margin, $longest, $steps): array {
            $held = new Held($margin, $longest);
            $answers = [];
            foreach ($steps as [$at, $step, $value]) {
                $clock = self::at($at);
                if ($step === 'until') {
                    $held->keepUntil(Secret::of('t'), new DateTimeImmutable((string) $value));
                    $answers[] = $held->current($clock) !== null;
                } elseif ($step === 'keep') {
                    $expires = \is_int($value) ? ",\"expires_in\":{$value}" : '';
                    $token = Token::read(new Response(200, null, "{\"access_token\":\"t\"{$expires}}"));
                    $answers[] = $held->keep($token, $clock);
                } else {
                    $answers[] = $held->current($clock) !== null;
                }
            }

            return $answers;
        };
    }

    /**
     * What a step's provider answers: once, `null` for nothing, or `false` where it is not asked.
     */
    private static function answering(Input $step): Response|false|null
    {
        if (!$step->has('answer')) {
            return false;
        }

        return $step->any('answer') === null ? null : self::response($step->object('answer'));
    }

    /** A service that gives `answer` once at `url`, as {@see self::answering()} reads it. */
    private static function service(Response|false|null $answer, Method $method, string $url): Scripted
    {
        return $answer === false ? Scripted::nothing() : Scripted::answering($method, $url, $answer);
    }

    /** @return Closure(): list<array<string, mixed>> */
    private static function keys(Input $input): Closure
    {
        $jwksUri = $input->has('jwks_uri') ? $input->maybe('jwks_uri') : self::ISSUER . '/keys';
        $settings = [];
        foreach (['least', 'most', 'last', 'between'] as $setting) {
            if ($input->has($setting)) {
                $settings[$setting] = $input->number($setting);
            }
        }
        $bytes = $input->has('most_bytes') ? $input->number('most_bytes') : null;
        $count = $input->has('most_keys') ? $input->number('most_keys') : null;
        $steps = array_map(
            static fn(Input $step): array => [
                $step->text('at'),
                $step->text('alg'),
                $step->maybe('kid'),
                self::answering($step),
            ],
            $input->objects('steps'),
        );

        return static function () use ($jwksUri, $settings, $bytes, $count, $steps): array {
            $document = json_encode(
                ['issuer' => self::ISSUER, 'jwks_uri' => $jwksUri],
                JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES,
            );
            $keys = new ProviderKeys(Metadata::readAllowingHttp(new Response(200, null, $document), self::ISSUER));
            foreach ($settings as $setting => $seconds) {
                $keys = $keys->{$setting}($seconds);
            }
            $limits = new Limits();
            $limits = $bytes === null ? $limits : $limits->bytes($bytes);
            $keys = $keys->limits($count === null ? $limits : $limits->keys($count));
            $answers = [];
            foreach ($steps as [$at, $alg, $kid, $answer]) {
                $client = self::service($answer, Method::Get, $keys->jwksUri);
                $algorithm = Algorithm::fromJws($alg) ?? throw new RuntimeException("no algorithm {$alg}");
                try {
                    $only = $keys->key($client, $algorithm, $kid, self::at($at))->only();
                    $key = json_decode((string) $only?->toPublicJson(), flags: JSON_THROW_ON_ERROR);
                    $answers[] = ['asked' => $client->asked(), 'key' => $key];
                } catch (OAuthError $error) {
                    $answers[] = ['asked' => $client->asked(), 'failed' => $error->kind()];
                }
            }

            return $answers;
        };
    }

    /** @return Closure(): array<string, string> */
    private static function assertion(Input $input): Closure
    {
        $made = [
            $input->text('issuer'),
            $input->text('subject'),
            $input->text('audience'),
            new DateTimeImmutable($input->text('issued')),
            $input->number('lasts'),
        ];
        [$id, $keyId] = [$input->maybe('id'), $input->maybe('key_id')];
        $claims = array_map(self::pair(...), $input->list('claims'));
        $order = $input->has('order') ? $input->texts('order') : null;
        $algorithm = $input->text('algorithm');
        $key = $input->has('key')
            ? json_encode($input->any('key'), JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)
            : null;

        return static function () use ($made, $id, $keyId, $claims, $order, $algorithm, $key): array {
            $assertion = new Assertion(...$made);
            $assertion = $id === null ? $assertion : $assertion->id($id);
            $assertion = $keyId === null ? $assertion : $assertion->keyId($keyId);
            foreach ($claims as [$name, $value]) {
                $assertion = $assertion->claim($name, $value);
            }
            $assertion = $order === null ? $assertion : $assertion->order($order);
            $signing = Algorithm::fromJws($algorithm) ?? throw new RuntimeException("no algorithm {$algorithm}");
            $signingInput = $assertion->signingInput($signing);
            if ($key === null) {
                return ['signing_input' => $signingInput];
            }
            $signer = Jwk::read($key)->signing() ?? throw new RuntimeException('the key signs');

            return ['signing_input' => $signingInput, 'assertion' => $assertion->sign($signing, $signer)->expose()];
        };
    }

    /** @return Closure(): array<string, string> */
    private static function pkce(Input $input): Closure
    {
        $bytes = $input->has('bytes') ? pack('C*', ...array_map(\intval(...), $input->list('bytes'))) : null;
        $text = $input->maybe('verifier');

        return static function () use ($bytes, $text): array {
            $verifier = $bytes === null ? new Verifier(Secret::of((string) $text)) : Verifier::fromBytes($bytes);

            return ['verifier' => $verifier->secret()->expose(), 'challenge' => $verifier->challenge()];
        };
    }

    /** @return Closure(): string */
    private static function authorization(Input $input): Closure
    {
        [$clientId, $state, $verifier] = [$input->text('client_id'), $input->text('state'), $input->text('verifier')];
        [$redirect, $scope] = [$input->maybe('redirect_uri'), $input->maybe('scope')];
        $with = array_map(self::pair(...), $input->list('with'));
        [$allowing, $endpoint] = [self::allowingHttp($input), $input->text('endpoint')];

        $made = [$clientId, $state, $verifier, $redirect, $scope];

        return static function () use ($made, $with, $allowing, $endpoint): string {
            [$clientId, $state, $verifier, $redirect, $scope] = $made;
            $authorization = new Authorization(
                $clientId,
                new State(Secret::of($state)),
                new Verifier(Secret::of($verifier)),
            );
            $authorization = $redirect === null ? $authorization : $authorization->redirectUri($redirect);
            $authorization = $scope === null ? $authorization : $authorization->scope($scope);
            foreach ($with as [$name, $value]) {
                $authorization = $authorization->with($name, $value);
            }
            $authorization = $allowing ? $authorization->allowingHttp() : $authorization;

            return $authorization->url($endpoint)->expose();
        };
    }

    /** @return Closure(): string */
    private static function callback(Input $input): Closure
    {
        [$url, $state, $issuer] = [$input->text('url'), $input->text('state'), $input->maybe('issuer')];

        return static fn(): string => Authorization::callback($url, new State(Secret::of($state)), $issuer)->expose();
    }

    /** @return Closure(): string */
    private static function discoveryUrl(Input $input): Closure
    {
        [$known, $issuer] = [WellKnown::from($input->text('well_known')), $input->text('issuer')];
        $allowing = self::allowingHttp($input);

        return static fn(): string => $allowing ? $known->urlAllowingHttp($issuer) : $known->url($issuer);
    }

    /** @return Closure(): array<string, mixed> */
    private static function discoveryRead(Input $input): Closure
    {
        $response = self::answeredWith($input->number('status'), $input->maybe('body'));
        $issuer = $input->text('issuer');
        $named = $input->has('endpoints') ? $input->texts('endpoints') : null;
        $allowing = self::allowingHttp($input);

        return static function () use ($response, $issuer, $named, $allowing): array {
            $metadata = match (true) {
                $named === null && !$allowing => Metadata::read($response, $issuer),
                $named === null => Metadata::readAllowingHttp($response, $issuer),
                !$allowing => Metadata::readEndpoints($response, $issuer, $named),
                default => Metadata::readEndpointsAllowingHttp($response, $issuer, $named),
            };
            $endpoints = [];
            foreach ($named ?? self::ENDPOINTS as $name) {
                $endpoint = $metadata->endpoint($name);
                if ($endpoint !== null) {
                    $endpoints[$name] = $endpoint;
                }
            }
            $supported = [];
            foreach (self::LISTS as $name) {
                $list = $metadata->supported($name);
                if ($list !== null) {
                    $supported[$name] = $list;
                }
            }

            return [
                'issuer' => $metadata->issuer,
                'endpoints' => (object) $endpoints,
                'supported' => (object) $supported,
                'pkce' => $metadata->pkce,
                'iss_parameter' => $metadata->issParameter,
            ];
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function deviceRead(Input $input): Closure
    {
        [$allowing, $response] = [self::allowingHttp($input), self::response($input)];

        return static fn(): array => self::failing(static function () use ($allowing, $response): array {
            $device = $allowing ? Device::readAllowingHttp($response) : Device::read($response);

            return ['device' => [
                'device_code' => $device->deviceCode()->expose(),
                'user_code' => $device->userCode()->expose(),
                'verification_uri' => $device->verificationUri,
                'verification_uri_complete' => $device->verificationUriComplete()?->expose(),
                'expires_in' => $device->expiresIn,
                'interval' => $device->interval,
            ]];
        });
    }

    /** @return Closure(): list<array<string, mixed>> */
    private static function poll(Input $input): Closure
    {
        $interval = $input->has('interval') ? $input->number('interval') : Device::INTERVAL;
        $steps = array_map(static function (Input $step): ?Response {
            if (!$step->has('timed_out')) {
                return self::response($step);
            }
            // A request that had no answer is named by `timed_out`, which says nothing more.
            $step->any('timed_out');

            return null;
        }, $input->objects('steps'));

        return static function () use ($interval, $steps): array {
            $polling = new Polling($interval);
            $answers = [];
            foreach ($steps as $answer) {
                $answers[] = $answer === null
                    ? ['wait' => $polling->timedOut()]
                    : self::failing(static function () use ($polling, $answer): array {
                        $token = $polling->read($answer);

                        return $token === null
                            ? ['wait' => $polling->interval]
                            : ['token' => $token->accessToken()->expose()];
                    });
            }

            return $answers;
        };
    }

    /** Where the keys of `issuer` are. */
    private static function keysUri(string $issuer): string
    {
        return rtrim($issuer, '/') . '/keys';
    }

    /** The keys of `issuer`, at its {@see self::keysUri()}. */
    private static function issuerKeys(string $issuer): ProviderKeys
    {
        $document = json_encode(
            ['issuer' => $issuer, 'jwks_uri' => self::keysUri($issuer)],
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES,
        );

        return new ProviderKeys(Metadata::read(new Response(200, null, $document), $issuer));
    }

    /**
     * The form `given` says.
     *
     * @return Closure(): TokenForm
     */
    private static function form(Input $given): Closure
    {
        $client = $given->text('client');
        $id = $given->has('id') ? [$given->maybe('id')] : [];
        [$scopes, $listed] = [$given->maybe('scopes'), $given->maybe('scopes_listed')];
        $roles = $given->has('roles') ? $given->texts('roles') : null;
        [$issuer, $neverFor] = [$given->maybe('issuer'), $given->texts('never_for')];
        $toldBy = array_map(
            static fn(Input $tell): array => [$tell->maybe('claim'), $tell->maybe('text'), $tell->any('audience')],
            $given->objects('told_by'),
        );

        return static function () use ($client, $id, $scopes, $listed, $roles, $issuer, $neverFor, $toldBy): TokenForm {
            $form = TokenForm::plain($client);
            if ($id !== []) {
                $form = $id[0] === null ? $form->withoutId() : $form->idIn($id[0]);
            }
            $form = $scopes === null ? $form : $form->scopesIn($scopes);
            $form = $listed === null ? $form : $form->scopesListedIn($listed);
            $form = $roles === null ? $form : $form->rolesIn($roles);
            $form = $issuer === null ? $form : $form->ofIssuer($issuer);
            foreach ($neverFor as $audience) {
                $form = $form->neverFor($audience);
            }
            foreach ($toldBy as [$claim, $said, $audience]) {
                $form = match (true) {
                    $claim !== null && $said !== null => $form->toldByText($claim, $said),
                    $claim !== null => $form->toldByClaim($claim),
                    $audience === true => $form->toldByAudience(),
                    default => throw new RuntimeException('a form is told by a claim, a text or the audience'),
                };
            }

            return $form;
        };
    }

    /**
     * What an API that takes the JWT access tokens `input` names makes of its token, written as
     * `form` has them, or as RFC 9068 has them where it is left out.
     *
     * @param (Closure(): TokenForm)|null $form
     * @return Closure(): array<string, mixed>
     */
    private static function access(Input $input, ?Closure $form): Closure
    {
        [$issuers, $audiences] = [$input->texts('issuers'), $input->texts('audiences')];
        $algorithms = array_map(
            static fn(string $name): Algorithm => Algorithm::fromJws($name) ?? throw new RuntimeException($name),
            $input->texts('algorithms'),
        );
        $leeway = $input->has('leeway') ? $input->number('leeway') : null;
        [$answer, $at, $token] = [self::answering($input), $input->text('at'), $input->text('token')];

        return static function () use ($issuers, $audiences, $algorithms, $leeway, $form, $answer, $at, $token): array {
            $api = new AccessTokens(self::issuerKeys($issuers[0]), $audiences[0], $algorithms, $form?->__invoke());
            foreach (\array_slice($issuers, 1) as $issuer) {
                $api = $api->withIssuer(self::issuerKeys($issuer));
            }
            foreach (\array_slice($audiences, 1) as $audience) {
                $api = $api->withAudience($audience);
            }
            $api = $leeway === null ? $api : $api->leeway($leeway);
            // The issuer that is asked is the one the token names, so its answer is given at the
            // last, which a case with several has its token name.
            $client = self::service($answer, Method::Get, self::keysUri($issuers[\count($issuers) - 1]));
            $clock = self::at($at);

            return self::told($client, static fn(): AccessToken => $api->check($client, Secret::of($token), $clock));
        };
    }

    /**
     * What came of the token `checked` checks, as a vector writes it: whether `client` was asked,
     * and the token as it is read, or why it is refused.
     *
     * @param Closure(): AccessToken $checked
     * @return array<string, mixed>
     */
    private static function told(Scripted $client, Closure $checked): array
    {
        try {
            $token = $checked();
        } catch (Refused $refused) {
            $told = ['asked' => $client->asked(), 'failed' => $refused->kind()];
            if ($refused->unchecked !== null) {
                $told['why'] = $refused->unchecked->kind();
            }

            return $told;
        }

        return ['asked' => $client->asked(), 'token' => [
            'issuer' => $token->issuer,
            'audiences' => $token->audiences,
            'subject' => $token->subject(),
            'client_id' => $token->clientId,
            'id' => $token->id(),
            'issued' => $token->issued?->getTimestamp(),
            'expires' => $token->expires?->getTimestamp(),
            'scopes' => $token->scopes,
            'roles' => $token->roles,
            'groups' => $token->groups,
            'entitlements' => $token->entitlements,
        ]];
    }

    /** @return Closure(): array<string, mixed> */
    private static function introspectionRequest(Input $input): Closure
    {
        [$endpoint, [$client, $bound]] = [$input->text('endpoint'), self::client($input)];
        [$allowing, $token] = [self::allowingHttp($input), $input->text('token')];

        return static function () use ($endpoint, $client, $bound, $allowing, $token): array {
            $api = $allowing
                ? Introspector::newAllowingHttp($endpoint, $client())
                : new Introspector($endpoint, $client());
            $inactive = Scripted::answering(Method::Post, $endpoint, new Response(200, null, '{"active":false}'));
            try {
                $api->check($inactive, Secret::of($token));
                throw new RuntimeException('an inactive token is taken');
            } catch (Refused $refused) {
                self::assertSame('inactive', $refused->kind());
            }
            self::assertCount(1, $inactive->sent, 'one request is sent');

            return self::sent($inactive->sent[0], false, $bound);
        };
    }

    /** @return Closure(): list<array<string, mixed>> */
    private static function introspected(Input $input): Closure
    {
        $issuer = $input->maybe('issuer');
        [$audiences, $prefixes] = [$input->texts('audiences'), $input->texts('prefixes')];
        $settings = [];
        foreach (['leeway' => 'leeway', 'keep' => 'keep', 'keep_refused' => 'keepRefused'] as $name => $setting) {
            if ($input->has($name)) {
                $settings[$setting] = $input->number($name);
            }
        }
        $steps = array_map(
            static fn(Input $step): array => [$step->text('at'), $step->text('token'), self::answering($step)],
            $input->objects('steps'),
        );

        return static function () use ($issuer, $audiences, $prefixes, $settings, $steps): array {
            $api = new Introspector(self::INTROSPECTED, Client::basic('notes-api', Secret::of('s3cr3t')));
            $api = $issuer === null ? $api : $api->issuer($issuer);
            foreach ($audiences as $audience) {
                $api = $api->audience($audience);
            }
            foreach ($prefixes as $prefix) {
                $api = $api->prefix($prefix);
            }
            foreach ($settings as $setting => $seconds) {
                $api = $api->{$setting}($seconds);
            }
            $answers = [];
            foreach ($steps as [$at, $token, $answer]) {
                $client = self::service($answer, Method::Post, self::INTROSPECTED);
                $clock = self::at($at);
                $answers[] = self::told(
                    $client,
                    static fn(): AccessToken => $api->check($client, Secret::of($token), $clock),
                );
            }

            return $answers;
        };
    }

    /** @return Closure(): array<string, string> */
    private static function resourceWrite(Input $input): Closure
    {
        [$resource, $allowing] = [$input->text('resource'), self::allowingHttp($input)];
        [$servers, $scopes] = [$input->texts('authorization_servers'), $input->texts('scopes')];
        [$methods, $name] = [$input->texts('bearer_methods'), $input->maybe('name')];

        return static function () use ($resource, $allowing, $servers, $scopes, $methods, $name): array {
            $api = $allowing ? ProtectedResource::newAllowingHttp($resource) : new ProtectedResource($resource);
            foreach ($servers as $issuer) {
                $api = $api->authorizationServer($issuer);
            }
            foreach ($scopes as $scope) {
                $api = $api->scope($scope);
            }
            foreach ($methods as $method) {
                $api = $api->bearerMethod($method);
            }
            $api = $name === null ? $api : $api->named($name);

            return ['url' => $api->metadataUrl, 'document' => $api->document()];
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function resourceRead(Input $input): Closure
    {
        $response = self::answeredWith($input->number('status'), $input->maybe('body'));
        [$resource, $allowing] = [$input->text('resource'), self::allowingHttp($input)];

        return static function () use ($response, $resource, $allowing): array {
            $api = $allowing
                ? ProtectedResource::readAllowingHttp($response, $resource)
                : ProtectedResource::read($response, $resource);

            return [
                'resource' => $api->resource,
                'authorization_servers' => $api->authorizationServers,
                'scopes' => $api->scopes,
                'bearer_methods' => $api->bearerMethods,
                'name' => $api->name,
            ];
        };
    }

    /** @return Closure(): array{status: int, header: string} */
    private static function challenge(Input $input): Closure
    {
        [$realm, $scopes, $resource] = [$input->maybe('realm'), $input->texts('scopes'), $input->maybe('resource')];
        [$fault, $refused] = [$input->maybe('fault'), $input->maybe('refused')];

        return static function () use ($realm, $scopes, $resource, $fault, $refused): array {
            $made = new BearerChallenge();
            $made = $realm === null ? $made : $made->realm($realm);
            foreach ($scopes as $scope) {
                $made = $made->scope($scope);
            }
            $made = $resource === null ? $made : $made->resource(new ProtectedResource($resource));
            $made = $fault === null ? $made : $made->fault(BearerFault::from($fault));
            $made = $refused === null ? $made : $made->refused(self::refusedFor($refused));
            $header = $made->header();

            return ['status' => $made->status, 'header' => $header];
        };
    }

    /**
     * A refusal of the kind `kind`, as an API's check makes one: of a token its issuer says
     * expired, or of one that lacks a scope.
     */
    private static function refusedFor(string $kind): Refused
    {
        $api = new Introspector(self::INTROSPECTED, Client::basic('notes-api', Secret::of('s3cr3t')));
        $said = match ($kind) {
            'expired' => '{"active":true,"exp":1767225000}',
            'insufficient_scope' => '{"active":true,"scope":"notes:read"}',
            default => throw new RuntimeException("no refusal {$kind}"),
        };
        $client = Scripted::answering(Method::Post, self::INTROSPECTED, new Response(200, null, $said));
        try {
            $api->check($client, Secret::of('opaque'), self::at('2026-01-01T00:00:00Z'))->granted(['notes:write']);
        } catch (Refused $refused) {
            return $refused;
        }
        throw new RuntimeException("{$kind} is not refused");
    }

    /**
     * What a case of `vendors/`, whose directories below it are `parts`, makes of `input`.
     *
     * @param list<string> $parts
     * @return Closure(): mixed
     */
    private static function vendors(array $parts, Input $input): Closure
    {
        [$vendor, $kind, $part] = $parts;

        return match ("{$vendor}/{$kind}") {
            'microsoft/scope' => self::of(Vendors\Microsoft::defaultScope(...), $input->text('resource')),
            'microsoft/tenant' => self::tenant($input->text('tenant')),
            'microsoft/endpoints' => self::microsoft($input->text('cloud'), $input->text('tenant')),
            'google/table' => self::google(...),
            'google/audience' => self::of(Vendors\Google::workloadAudience(...), $input->text('provider')),
            'forge/endpoints' => self::forge($input->text('forge'), $input->maybe('base')),
            'forge/info' => $part === 'request'
                ? self::tokenInfoRequest($input)
                : self::tokenInfo(self::response($input)),
            default => $vendor === 'access'
                ? self::access($input, self::vendorForm($input))
                : throw new RuntimeException("no kind of case vendors/{$vendor}/{$kind}"),
        };
    }

    /**
     * What `made` makes of `given`, when it is asked.
     *
     * @param Closure(string): mixed $made
     * @return Closure(): mixed
     */
    private static function of(Closure $made, string $given): Closure
    {
        return static fn(): mixed => $made($given);
    }

    /** @return Closure(): array<string, mixed> */
    private static function tenant(string $text): Closure
    {
        return static function () use ($text): array {
            $tenant = new Vendors\Tenant($text);

            return ['kind' => $tenant->kind->value, 'one' => $tenant->one];
        };
    }

    /** @return Closure(): array<string, ?string> */
    private static function microsoft(string $cloud, string $tenant): Closure
    {
        return static function () use ($cloud, $tenant): array {
            [$cloud, $tenant] = [Vendors\Cloud::from($cloud), new Vendors\Tenant($tenant)];

            return [
                'login' => Vendors\Microsoft::login($cloud),
                'graph' => Vendors\Microsoft::graph($cloud),
                'federation_audience' => Vendors\Microsoft::federationAudience($cloud),
                'token' => Vendors\Microsoft::tokenUrl($cloud, $tenant),
                'authorize' => Vendors\Microsoft::authorizeUrl($cloud, $tenant),
                'openid_configuration' => Vendors\Microsoft::openidConfiguration($cloud, $tenant),
                'issuer' => Vendors\Microsoft::issuer($cloud, $tenant),
            ];
        };
    }

    /** @return array<string, mixed> */
    private static function google(): array
    {
        return [
            'token_url' => Vendors\Google::TOKEN_URL,
            'issuer' => Vendors\Google::ISSUER,
            'id_token_issuers' => Vendors\Google::idTokenIssuers(),
            'lifetime' => Vendors\Google::LIFETIME,
            'sts_token_url' => Vendors\Google::STS_TOKEN_URL,
            'openid_configuration' => WellKnown::OpenIdConfiguration->url(Vendors\Google::ISSUER),
        ];
    }

    /** @return Closure(): array<string, ?string> */
    private static function forge(string $forge, ?string $base): Closure
    {
        return static function () use ($forge, $base): array {
            $forge = Vendors\Forge::from($forge);
            $instance = $base === null ? Vendors\Instance::public($forge) : Vendors\Instance::at($forge, $base);

            return [
                'base' => $instance->base,
                'authorize' => $instance->authorizeUrl,
                'token' => $instance->tokenUrl,
                'issuer' => $instance->issuer,
                'device' => $instance->deviceAuthorizationUrl,
                'revocation' => $instance->revocationUrl,
                'token_info' => $instance->tokenInfoUrl,
            ];
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function tokenInfoRequest(Input $input): Closure
    {
        [$endpoint, $token] = [$input->text('endpoint'), $input->text('token')];

        return static fn(): array => self::sent(
            Vendors\TokenInfo::request($endpoint, Secret::of($token)),
            false,
            false,
        );
    }

    /** @return Closure(): array<string, mixed> */
    private static function tokenInfo(Response $answer): Closure
    {
        return static fn(): array => self::failing(static function () use ($answer): array {
            $info = Vendors\TokenInfo::read($answer);

            return [
                'owner' => $info->owner,
                'scopes' => $info->scopes,
                'expires_in' => $info->expiresIn,
                'application' => $info->application,
                'created' => $info->created?->format('Y-m-d\TH:i:s\Z'),
            ];
        });
    }

    /**
     * The form of the vendor `input` names, for its first issuer.
     *
     * @return Closure(): TokenForm
     */
    private static function vendorForm(Input $input): Closure
    {
        $vendor = $input->text('vendor');
        $issuer = $input->texts('issuers')[0] ?? '';
        [$cloud, $tenant] = $vendor === 'microsoft' ? [$input->text('cloud'), $input->text('tenant')] : ['', ''];

        return static fn(): TokenForm => match ($vendor) {
            'keycloak' => Vendors\Keycloak::tokenForm(),
            'auth0' => Vendors\Auth0::tokenForm(),
            'okta' => Vendors\Okta::tokenForm($issuer),
            'microsoft' => Vendors\Microsoft::tokenForm(Vendors\Cloud::from($cloud), new Vendors\Tenant($tenant)),
            default => throw new RuntimeException('no such vendor'),
        };
    }
}
