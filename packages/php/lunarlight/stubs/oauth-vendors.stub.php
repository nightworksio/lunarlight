<?php

// The classes ext-lunarlight registers for `oauth` under `Lunarlight\OAuth\Vendors\`, as PHP
// declares them, for an analysis and for an editor: what the services that write OAuth their own
// way need, Microsoft's clouds and tenants, Google's endpoints, the forms of Keycloak's, Auth0's and
// Okta's access tokens, and a forge's endpoints and what GitLab says of a token. It is never
// loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\OAuth\Vendors {
    use DateTimeImmutable;
    use Error;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\OAuth\OAuthError;
    use Lunarlight\OAuth\TokenForm;
    use Lunarlight\Secret\Secret;
    use SensitiveParameter;
    use ValueError;

    /** A Microsoft cloud, which has endpoints of its own, by the name each has in every language. */
    enum Cloud: string
    {
        /** Microsoft's public, global cloud. */
        case Public = 'public';

        /** Azure Government, for Office 365 GCC High (US Government L4). */
        case UsGovernment = 'us_government';

        /**
         * Azure Government, for the Department of Defense's environment (US Government L5), whose
         * Microsoft Graph is a host of its own.
         */
        case UsGovernmentDod = 'us_government_dod';

        /** Microsoft's cloud in China, operated by 21Vianet. */
        case China = 'china';
    }

    /** What a tenant names, by the name each has in every language. */
    enum TenantKind: string
    {
        /** One tenant, by its id: a GUID. */
        case Id = 'id';

        /** One tenant, by one of its domains. */
        case Domain = 'domain';

        /** Any tenant, and any personal account. */
        case Common = 'common';

        /** Any tenant's work or school account. */
        case Organizations = 'organizations';

        /** Personal Microsoft accounts alone. */
        case Consumers = 'consumers';
    }

    /**
     * A Microsoft Entra tenant, as an endpoint names it: one tenant, by its id or a domain, or one
     * of the names that let several sign in.
     */
    final class Tenant
    {
        /** As it is written in an endpoint. */
        public readonly string $text;

        /** What it names. */
        public readonly TenantKind $kind;

        /**
         * Whether it is one tenant, by its id or a domain, and not one of the three words that let
         * several sign in.
         */
        public readonly bool $one;

        /**
         * The tenant `text` names: a GUID, a domain, `common`, `organizations` or `consumers`.
         *
         * @throws OAuthError of `bad_setting` where it is none of them
         */
        public function __construct(string $text)
        {
        }
    }

    /**
     * Microsoft Entra ID: the endpoints of each cloud and tenant, and how its access tokens are
     * written. Only its static methods are called.
     */
    final class Microsoft
    {
        private function __construct()
        {
        }

        /** Where `cloud` signs in. */
        public static function login(Cloud $cloud): string
        {
        }

        /** Where `cloud`'s Microsoft Graph is. */
        public static function graph(Cloud $cloud): string
        {
        }

        /**
         * The audience a token another party issued is exchanged under, for a federated credential
         * of `cloud`.
         */
        public static function federationAudience(Cloud $cloud): string
        {
        }

        /**
         * The v2.0 issuer `tenant`'s tokens name in `cloud`, where it is named by its id: one named
         * by a domain or one of the three words has the id its discovery document names.
         */
        public static function issuer(Cloud $cloud, Tenant $tenant): ?string
        {
        }

        /** The token endpoint of `tenant` in `cloud`. */
        public static function tokenUrl(Cloud $cloud, Tenant $tenant): string
        {
        }

        /** The authorization endpoint of `tenant` in `cloud`. */
        public static function authorizeUrl(Cloud $cloud, Tenant $tenant): string
        {
        }

        /** Where the metadata of `tenant` in `cloud` is published. */
        public static function openidConfiguration(Cloud $cloud, Tenant $tenant): string
        {
        }

        /**
         * The scope that asks for every permission an application was granted on `resource`:
         * `{resource}/.default`.
         */
        public static function defaultScope(string $resource): string
        {
        }

        /**
         * How `tenant`'s v2.0 access tokens are written in `cloud`, for its own issuer: v1.0 tokens
         * are refused, by their issuer.
         *
         * @throws OAuthError of `bad_setting` where `tenant` is not named by its id
         */
        public static function tokenForm(Cloud $cloud, Tenant $tenant): TokenForm
        {
        }
    }

    /**
     * Google's endpoints, and the audience a workload identity provider is asked under. Only its
     * constants and its static methods are read.
     */
    final class Google
    {
        /** Its token endpoint. */
        public const string TOKEN_URL = 'https://oauth2.googleapis.com/token';

        /** The issuer of its tokens, as its metadata names it. */
        public const string ISSUER = 'https://accounts.google.com';

        /** The most seconds an assertion of a service account lasts. */
        public const int LIFETIME = 3600;

        /**
         * The token endpoint of its security token service, where a token another party issued is
         * exchanged.
         */
        public const string STS_TOKEN_URL = 'https://sts.googleapis.com/v1/token';

        private function __construct()
        {
        }

        /**
         * The issuers its ID tokens name: `ISSUER`, and the same without its scheme, as older
         * tokens write it.
         *
         * @return list<string>
         */
        public static function idTokenIssuers(): array
        {
        }

        /**
         * The audience a token is exchanged under for the workload identity provider `provider`,
         * its full resource name.
         */
        public static function workloadAudience(string $provider): string
        {
        }
    }

    /**
     * Keycloak, whose access tokens are told from its ID tokens by their claim `typ`, `Bearer` and
     * not `ID`, and hold their roles in `realm_access`. Only its static method is called.
     */
    final class Keycloak
    {
        private function __construct()
        {
        }

        /** How its access tokens are written. */
        public static function tokenForm(): TokenForm
        {
        }
    }

    /**
     * Auth0, whose access tokens are told from its ID tokens by their audience, and name their
     * client in `azp`. Only its static method is called.
     */
    final class Auth0
    {
        private function __construct()
        {
        }

        /** How its access tokens are written. */
        public static function tokenForm(): TokenForm
        {
        }
    }

    /**
     * Okta, whose authorization servers write access tokens their own way. Only its static method
     * is called.
     */
    final class Okta
    {
        private function __construct()
        {
        }

        /**
         * How the access tokens of the authorization server `issuer` are written.
         *
         * @throws OAuthError of `bad_setting` where `issuer` is no custom authorization server's,
         *                    `https://{domain}/oauth2/{id}`: the organization's own server's tokens are for Okta
         *                    to check alone
         */
        public static function tokenForm(string $issuer): TokenForm
        {
        }
    }

    /** A forge a person signs in to, by the name each has in every language. */
    enum Forge: string
    {
        /** GitHub, a GitHub Enterprise Server or a GHE.com tenant. */
        case GitHub = 'github';

        /** GitLab.com, or a self-managed GitLab. */
        case GitLab = 'gitlab';

        /** Forgejo, such as Codeberg, and Gitea, which reads and answers alike. */
        case Forgejo = 'forgejo';
    }

    /**
     * A forge at a host, where a person signs in to it: its endpoints, each below its root. It
     * holds no credential.
     */
    final class Instance
    {
        /** Which forge it is. */
        public readonly Forge $forge;

        /** Its root, with no `/` at the end. */
        public readonly string $base;

        /** Where a browser is sent to sign in (RFC 6749, section 3.1). */
        public readonly string $authorizeUrl;

        /** Where a code is exchanged and a token refreshed (RFC 6749, section 3.2). */
        public readonly string $tokenUrl;

        /**
         * Where a device asks for its codes (RFC 8628): GitHub's, for an app whose settings enable
         * the device flow, and GitLab's. None for Forgejo, which has no such grant.
         */
        public readonly ?string $deviceAuthorizationUrl;

        /**
         * Where a token is revoked (RFC 7009): GitLab's. None for GitHub and Forgejo, which revoke
         * one otherwise.
         */
        public readonly ?string $revocationUrl;

        /** Where a token says what it is, as `TokenInfo` asks and reads it: GitLab's alone. */
        public readonly ?string $tokenInfoUrl;

        /**
         * The issuer its discovery document and its ID tokens name, where it is an `OpenID`
         * provider: a GitLab's and a Forgejo's own root. None for GitHub, which issues no ID token
         * to whoever signs a person in.
         */
        public readonly ?string $issuer;

        /**
         * Refuses to make one: only its factories do (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /** The public instance of `forge`: github.com, GitLab.com or Codeberg. */
        public static function public(Forge $forge): self
        {
        }

        /**
         * The instance of `forge` whose web pages are below `base`, such as `https://git.example`:
         * a GitHub Enterprise Server or a GHE.com tenant, a self-managed GitLab, or a Forgejo. The
         * base is written as the instance names itself, since that is its issuer, and a `/` at its
         * end is left out.
         *
         * @throws OAuthError of `bad_url` where `base` is no `https` URL a credential may be sent
         *                    below, and of `bad_setting` where its path is one a client would send as another, or
         *                    where it has a path and the forge is GitHub
         */
        public static function at(Forge $forge, string $base): self
        {
        }
    }

    /**
     * What GitLab's `/oauth/token/info` says of an access token: whose it is, what it may do, how
     * long it still lasts, and which application it was given to. It is asked with the token alone,
     * so an API that is handed tokens asks `$application` whose they are too. It holds no
     * credential.
     */
    final class TokenInfo
    {
        /**
         * The id on the instance of the account it was given for. None for a token an application
         * was given for itself.
         */
        public readonly ?int $owner;

        /**
         * The scopes it was granted, which may be fewer than were asked for.
         *
         * @var list<string>
         */
        public readonly array $scopes;

        /** How many seconds it still lasts from when it was asked, where it expires at all. */
        public readonly ?int $expiresIn;

        /** The id of the application it was given to: its `client_id`. */
        public readonly ?string $application;

        /** When it was given, as a `DateTimeImmutable`. */
        public readonly ?DateTimeImmutable $created;

        /**
         * Refuses to make one: only `read()` does (see `never_made`).
         *
         * @throws Error always
         */
        private function __construct()
        {
        }

        /**
         * The request that asks `endpoint`, `Instance::$tokenInfoUrl`, what `token` is: a sealed
         * `GET` that carries it as a bearer.
         *
         * @throws OAuthError of `bad_url` where `endpoint` is not one a credential may be sent to,
         *                    and of `bad_setting` where a header cannot carry the token as it is
         * @throws ValueError where it is not UTF-8
         */
        public static function request(
            string $endpoint,
            #[SensitiveParameter]
            Secret $token,
        ): Request {
        }

        /**
         * What `response` says of the token.
         *
         * @throws OAuthError of `refused` where GitLab refuses it, named by its code,
         *                    `invalid_token` for a token that expired, was revoked or is none; of `busy` for `429`
         *                    and `503`; of `too_large` where the answer is longer than is read; and of `malformed`
         *                    where it is not what a token is described by
         * @throws Error where the response was not made by the extension
         */
        public static function read(Response $response): self
        {
        }
    }
}
