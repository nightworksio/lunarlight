<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use DateTimeImmutable;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\Device;
use Lunarlight\OAuth\DeviceAuthorization;
use Lunarlight\OAuth\Exchange;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\OAuthError;
use Lunarlight\OAuth\Polling;
use Lunarlight\OAuth\Preview;
use Lunarlight\OAuth\Revocation;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\Verifier;
use Lunarlight\OAuth\WellKnown;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * The cases of `vectors/oauth/` that a client's requests are: the requests it writes for a grant, a
 * device and a revocation, what each previews, how their answers are read, a held token, and
 * discovery. OAuthVectorsTest answers each by it, with the helpers it shares with the other
 * families.
 */
trait OAuthRequestCases
{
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

            return self::settled($grant, $set);
        };
    }

    /** The token exchange of `subject`, with its actor where it has one. */
    private static function exchange(string $subject, string $type, ?string $actor, ?string $actorType): Exchange
    {
        $exchange = new Exchange(Secret::of($subject), $type);

        return $actor === null ? $exchange : $exchange->actor(Secret::of($actor), (string) $actorType);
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

            return self::settled($made, $set);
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

            return self::settled($made, $set);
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
}
