<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Http\Response;
use Lunarlight\OAuth\Internal\Address;
use Lunarlight\OAuth\Internal\Answer;
use SensitiveParameter;

/**
 * What a service says of itself: its issuer, its endpoints, and what it supports.
 *
 * Only an answer that names the issuer that was asked for is read (RFC 8414, section 3.3; OpenID
 * Connect Discovery 1.0, section 4.3), and only one whose endpoints are each a URL a credential
 * may be sent to.
 */
final readonly class Metadata
{
    /** The endpoints the metadata may name, each read as a URL a credential may be sent to. */
    public const array ENDPOINTS = [
        'authorization_endpoint',
        'token_endpoint',
        'userinfo_endpoint',
        'jwks_uri',
        'registration_endpoint',
        'revocation_endpoint',
        'introspection_endpoint',
        'device_authorization_endpoint',
        'end_session_endpoint',
    ];

    /** The lists the metadata may give, each read as a list of strings. */
    public const array LISTS = [
        'scopes_supported',
        'response_types_supported',
        'grant_types_supported',
        'code_challenge_methods_supported',
        'token_endpoint_auth_methods_supported',
        'token_endpoint_auth_signing_alg_values_supported',
        'id_token_signing_alg_values_supported',
        'subject_types_supported',
        'claims_supported',
    ];

    /**
     * @param array<string, string> $endpoints
     * @param array<string, list<string>> $lists
     */
    private function __construct(
        /** The issuer, as it was asked for and named. */
        public string $issuer,
        #[SensitiveParameter]
        private array $endpoints,
        #[SensitiveParameter]
        private array $lists,
        /**
         * Whether it names itself in every authorization answer, as `iss`, so that
         * {@see Authorization::callback()} is to be handed the issuer (RFC 9207, section 3).
         */
        public bool $issParameter,
    ) {}

    /**
     * The metadata `response` gives for `issuer`, which must name it as it was written, byte for
     * byte.
     *
     * @throws Failure {@see Reason::Busy}, {@see Reason::Refused} and {@see Reason::TooLarge} as
     *                 {@see Token::read()} answers them; {@see Reason::Malformed} where it is not one
     *                 JSON object, each member once, whose endpoints are strings and whose lists are
     *                 lists of strings; {@see Reason::Issuer} where it names no issuer or another;
     *                 and {@see Reason::Url} where an endpoint is not one a credential may be sent to
     */
    public static function read(#[SensitiveParameter] Response $response, string $issuer): self
    {
        return self::readOver($response, $issuer, false);
    }

    /**
     * The same, taking endpoints that are plain `http` to any host, and not to this machine's
     * alone. The URLs it gives are then handed to {@see Grant::allowingHttp()} and
     * {@see Authorization::allowingHttp()}.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     *
     * @throws Failure as {@see Metadata::read()} says, but for plain `http`
     */
    public static function readAllowingHttp(#[SensitiveParameter] Response $response, string $issuer): self
    {
        return self::readOver($response, $issuer, true);
    }

    /**
     * The endpoint `name`, such as `token_endpoint` or `jwks_uri`, where it is named: one of
     * {@see Metadata::ENDPOINTS}.
     */
    public function endpoint(string $name): ?string
    {
        return $this->endpoints[$name] ?? null;
    }

    /** The authorization endpoint, where it is named. */
    public function authorizationEndpoint(): ?string
    {
        return $this->endpoint('authorization_endpoint');
    }

    /** The token endpoint, where it is named. */
    public function tokenEndpoint(): ?string
    {
        return $this->endpoint('token_endpoint');
    }

    /** Where its signing keys are published, where it says. */
    public function jwksUri(): ?string
    {
        return $this->endpoint('jwks_uri');
    }

    /**
     * The list `name`, such as `scopes_supported`, where it is given: one of
     * {@see Metadata::LISTS}.
     *
     * @return ?list<string>
     */
    public function supported(string $name): ?array
    {
        return $this->lists[$name] ?? null;
    }

    /**
     * Whether it takes a PKCE challenge of the method `S256`, as its
     * `code_challenge_methods_supported` says. A service that does not list it may still take
     * it, but has not said so (RFC 8414, section 2).
     */
    public function pkce(): bool
    {
        return \in_array('S256', $this->supported('code_challenge_methods_supported') ?? [], true);
    }

    /** @throws Failure */
    private static function readOver(
        #[SensitiveParameter]
        Response $response,
        #[SensitiveParameter]
        string $issuer,
        bool $anywhere,
    ): self {
        $root = Answer::object(Answer::body($response));
        if (Answer::text($root, 'issuer') !== $issuer) {
            throw new Failure(Reason::Issuer);
        }
        $endpoints = [];
        foreach (self::ENDPOINTS as $name) {
            $url = Answer::text($root, $name);
            if ($url !== null) {
                $endpoints[$name] = Address::secure($url, false, $anywhere);
            }
        }
        $lists = [];
        foreach (self::LISTS as $name) {
            $list = $root->member($name);
            if ($list !== null) {
                $lists[$name] = self::texts($list);
            }
        }
        $iss = $root->member('authorization_response_iss_parameter_supported') ?? false;

        return new self($issuer, $endpoints, $lists, \is_bool($iss) ? $iss : throw new Failure(Reason::Malformed));
    }

    /**
     * `list`, where it is a list of strings: `malformed` otherwise.
     *
     * @return list<string>
     */
    private static function texts(#[SensitiveParameter] mixed $list): array
    {
        $texts = [];
        foreach (\is_array($list) ? $list : throw new Failure(Reason::Malformed) as $item) {
            $texts[] = \is_string($item) ? $item : throw new Failure(Reason::Malformed);
        }

        return $texts;
    }
}
