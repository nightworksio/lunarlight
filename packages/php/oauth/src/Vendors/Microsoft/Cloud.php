<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Vendors\Microsoft;

/**
 * A Microsoft cloud, each with its own sign-in host, its own Microsoft Graph and its own audience
 * for a federated credential, by the name it has in every language
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/authentication-national-cloud>;
 * <https://learn.microsoft.com/en-us/graph/deployments>). Office 365 GCC signs in and reaches Graph
 * at the public cloud's hosts, so it is {@see Cloud::Public}.
 *
 * The issuer a discovery document names is not the address it was asked at, in two ways: it names
 * the tenant by its id, whatever the tenant was asked by, and in China it names another host than
 * the one signed in at. {@see Cloud::issuer()} is the issuer a tenant's documents and tokens name,
 * which is known beforehand only for a tenant named by its id.
 */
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

    /** The base URL of its sign-in service, without a `/` at its end. */
    public function login(): string
    {
        return match ($this) {
            self::Public => 'https://login.microsoftonline.com',
            self::UsGovernment, self::UsGovernmentDod => 'https://login.microsoftonline.us',
            self::China => 'https://login.chinacloudapi.cn',
        };
    }

    /**
     * The base URL of its Microsoft Graph, without a `/` at its end: the resource whose default
     * scope a token for Graph asks for.
     */
    public function graph(): string
    {
        return match ($this) {
            self::Public => 'https://graph.microsoft.com',
            self::UsGovernment => 'https://graph.microsoft.us',
            self::UsGovernmentDod => 'https://dod-graph.microsoft.us',
            self::China => 'https://microsoftgraph.chinacloudapi.cn',
        };
    }

    /**
     * The audience a federated identity credential expects of the token it trusts in place of a
     * secret, such as a CI job's, which the job asks its own issuer for and hands over as the
     * client's assertion
     * (<https://learn.microsoft.com/en-us/entra/workload-id/workload-identity-federation-create-trust>,
     * "audiences").
     */
    public function federationAudience(): string
    {
        return match ($this) {
            self::Public => 'api://AzureADTokenExchange',
            self::UsGovernment, self::UsGovernmentDod => 'api://AzureADTokenExchangeUSGov',
            self::China => 'api://AzureADTokenExchangeChina',
        };
    }

    /**
     * The issuer `tenant`'s discovery document and its tokens name, the v2.0 one, where `tenant`
     * is an id: `{host}/{id}/v2.0`
     * (<https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference>,
     * the `iss` claim). Null for a domain or one of the three words, whose documents name a tenant
     * id the caller is not given here.
     */
    public function issuer(Tenant $tenant): ?string
    {
        $host = $this === self::China ? 'https://login.partner.microsoftonline.cn' : $this->login();

        return $tenant->kind === TenantKind::Id ? "{$host}/{$tenant}/v2.0" : null;
    }

    /** The token endpoint of `tenant`, the v2.0 one. */
    public function tokenUrl(Tenant $tenant): string
    {
        return "{$this->login()}/{$tenant}/oauth2/v2.0/token";
    }

    /** The authorization endpoint of `tenant`, the v2.0 one, which a browser is sent to for a code. */
    public function authorizeUrl(Tenant $tenant): string
    {
        return "{$this->login()}/{$tenant}/oauth2/v2.0/authorize";
    }

    /** Where the discovery document of `tenant` is published. */
    public function openidConfiguration(Tenant $tenant): string
    {
        return "{$this->login()}/{$tenant}/v2.0/.well-known/openid-configuration";
    }
}
