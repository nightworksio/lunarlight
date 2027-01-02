// The Microsoft identity platform (Microsoft Entra ID) in each of Microsoft's clouds, and the tenant
// a sign-in is made under.
//
// Every endpoint of the platform has the tenant in its path: `{login}/{tenant}/oauth2/v2.0/token`
// and `…/authorize`, and the discovery document at
// `{login}/{tenant}/v2.0/.well-known/openid-configuration`
// (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc>). The tenant is
// what the caller is given, often from a setting, so it is checked before it is written into a
// path: a tenant of `..` or with a `/` in it would send the credential to another path of the host
// than the token endpoint.
//
// The issuer a discovery document names is not the address it was asked at, in two ways: it names
// the tenant by its id, whatever the tenant was asked by, and in China it names another host than
// the one signed in at. `Cloud.issuer` is the issuer a tenant's documents and tokens name, which is
// known beforehand only for a tenant named by its id.
//
// An API that is handed access tokens names the tenant it takes them of by that id too: `tokenForm` is
// how the platform writes them.

import { trimmedEnd } from '@nightworksio/lunarlight-shared';

import { Failure } from '../failure.ts';
import { TokenForm } from '../token-form.ts';

/**
 * What a {@link Tenant} names: `id`, one tenant by its id, a GUID; `domain`, one tenant by a domain
 * verified for it, such as `contoso.onmicrosoft.com`; `common`, any work or school account or any
 * personal Microsoft account; `organizations`, any work or school account; `consumers`, any
 * personal Microsoft account.
 */
export type TenantKind = 'id' | 'domain' | 'common' | 'organizations' | 'consumers';

/** The most bytes of a host name, and of one of its labels (RFC 1035, section 2.3.4). */
const MOST_BYTES = 253;
const MOST_LABEL_BYTES = 63;

/**
 * The tenant a sign-in is made under, checked to be one a path may hold.
 *
 * It is a tenant's id, a GUID in hexadecimal of either case; a domain of it, a host name of two
 * labels or more and without the root's dot; or one of the words `common`, `organizations` and
 * `consumers`, in lower case. Each of these is letters, digits, `-` and `.` alone, so it is written
 * into a path as it is and names one segment of it. It is kept as it was written.
 *
 * An app's own sign-in, the client credentials grant, is made under one tenant, by its id or one of
 * its domains, and never under one of the three words
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>,
 * the `tenant` parameter): {@link Tenant.isOne} says which a tenant is.
 */
export class Tenant {
    /** The tenant as it was written. */
    readonly written: string;
    /** What it names. */
    readonly kind: TenantKind;

    private constructor(written: string, kind: TenantKind) {
        this.written = written;
        this.kind = kind;
    }

    /** `text`, where it is a tenant: `bad_setting` where it is no tenant's id, no domain and none of the three words. */
    static of(text: string): Tenant {
        if (text === 'common' || text === 'organizations' || text === 'consumers') {
            return new Tenant(text, text);
        }
        if (/^[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}$/.test(text)) {
            return new Tenant(text, 'id');
        }
        if (isDomain(text)) {
            return new Tenant(text, 'domain');
        }
        throw new Failure('bad_setting');
    }

    /** Whether it names one tenant, by its id or a domain, as an app's own sign-in with the client credentials grant needs. */
    isOne(): boolean {
        return this.kind === 'id' || this.kind === 'domain';
    }

    /** The tenant as it was written. */
    toString(): string {
        return this.written;
    }
}

/**
 * Whether `text` is a domain a tenant may have verified: a host name of two labels or more, without
 * the root's dot, which would make it another segment than the one Microsoft knows. A label is
 * letters, digits and hyphens, and neither begins nor ends with a hyphen, and the last is no
 * number, which a URL parser would read as an address.
 */
function isDomain(text: string): boolean {
    const labels = text.split('.');
    return (
        text.length <= MOST_BYTES &&
        labels.length > 1 &&
        labels.every(
            (label) =>
                label.length <= MOST_LABEL_BYTES &&
                /^[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?$/.test(label),
        ) &&
        !/^(?:\d+|0[xX][\da-fA-F]*)$/.test(text.slice(text.lastIndexOf('.') + 1))
    );
}

/** What a cloud is: its sign-in host, its issuers' host, its Microsoft Graph and its federation audience. */
interface Hosts {
    readonly login: string;
    readonly issuers: string;
    readonly graph: string;
    readonly audience: string;
}

/**
 * A Microsoft cloud, each with its own sign-in host, its own Microsoft Graph and its own audience
 * for a federated credential, by the name it has in every language
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/authentication-national-cloud>;
 * <https://learn.microsoft.com/en-us/graph/deployments>). Office 365 GCC signs in and reaches Graph
 * at the public cloud's hosts, so it is {@link Cloud.PUBLIC}.
 */
export class Cloud {
    /** Microsoft's public, global cloud. */
    static readonly PUBLIC: Cloud = new Cloud('public', {
        login: 'https://login.microsoftonline.com',
        issuers: 'https://login.microsoftonline.com',
        graph: 'https://graph.microsoft.com',
        audience: 'api://AzureADTokenExchange',
    });

    /** Azure Government, for Office 365 GCC High (US Government L4). */
    static readonly US_GOVERNMENT: Cloud = new Cloud('us_government', {
        login: 'https://login.microsoftonline.us',
        issuers: 'https://login.microsoftonline.us',
        graph: 'https://graph.microsoft.us',
        audience: 'api://AzureADTokenExchangeUSGov',
    });

    /**
     * Azure Government, for the Department of Defense's environment (US Government L5), whose
     * Microsoft Graph is a host of its own.
     */
    static readonly US_GOVERNMENT_DOD: Cloud = new Cloud('us_government_dod', {
        login: 'https://login.microsoftonline.us',
        issuers: 'https://login.microsoftonline.us',
        graph: 'https://dod-graph.microsoft.us',
        audience: 'api://AzureADTokenExchangeUSGov',
    });

    /** Microsoft's cloud in China, operated by 21Vianet, whose documents name their issuers under another host. */
    static readonly CHINA: Cloud = new Cloud('china', {
        login: 'https://login.chinacloudapi.cn',
        issuers: 'https://login.partner.microsoftonline.cn',
        graph: 'https://microsoftgraph.chinacloudapi.cn',
        audience: 'api://AzureADTokenExchangeChina',
    });

    /** Every cloud, in the order they are declared. */
    static readonly ALL: readonly Cloud[] = [
        Cloud.PUBLIC,
        Cloud.US_GOVERNMENT,
        Cloud.US_GOVERNMENT_DOD,
        Cloud.CHINA,
    ];

    /** The cloud's name, in `snake_case`: the word a vector names it by, the same in every language. */
    readonly name: 'public' | 'us_government' | 'us_government_dod' | 'china';
    readonly #hosts: Hosts;

    private constructor(name: Cloud['name'], hosts: Hosts) {
        this.name = name;
        this.#hosts = hosts;
    }

    /** The base URL of its sign-in service, without a `/` at its end. */
    login(): string {
        return this.#hosts.login;
    }

    /** The base URL of its Microsoft Graph, without a `/` at its end: the resource whose {@link defaultScope} a token for Graph asks for. */
    graph(): string {
        return this.#hosts.graph;
    }

    /**
     * The audience a federated identity credential expects of the token it trusts in place of a
     * secret, such as a CI job's, which the job asks its own issuer for and hands over as the
     * client's assertion
     * (<https://learn.microsoft.com/en-us/entra/workload-id/workload-identity-federation-create-trust>,
     * "audiences").
     */
    federationAudience(): string {
        return this.#hosts.audience;
    }

    /**
     * The issuer `tenant`'s discovery document and its tokens name, the v2.0 one, where `tenant` is
     * an id: `{host}/{id}/v2.0`
     * (<https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference>, the
     * `iss` claim). Nothing for a domain or one of the three words, whose documents name a tenant
     * id the caller is not given here.
     */
    issuer(tenant: Tenant): string | undefined {
        return tenant.kind === 'id' ? `${this.#hosts.issuers}/${tenant.written}/v2.0` : undefined;
    }

    /** The token endpoint of `tenant`, the v2.0 one. */
    tokenUrl(tenant: Tenant): string {
        return `${this.login()}/${tenant.written}/oauth2/v2.0/token`;
    }

    /** The authorization endpoint of `tenant`, the v2.0 one, which a browser is sent to for a code. */
    authorizeUrl(tenant: Tenant): string {
        return `${this.login()}/${tenant.written}/oauth2/v2.0/authorize`;
    }

    /** Where the discovery document of `tenant` is published. */
    openidConfiguration(tenant: Tenant): string {
        return `${this.login()}/${tenant.written}/v2.0/.well-known/openid-configuration`;
    }
}

/**
 * The scope of a token for `resource`, such as {@link Cloud.graph}: its address without a `/` at
 * its end, and `/.default`, which asks for every permission the app was granted on it. The resource
 * a token is for is named in its scope, and not by RFC 8707's `resource` parameter
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>,
 * the `scope` parameter).
 */
export function defaultScope(resource: string): string {
    return `${trimmedEnd(resource, '/')}/.default`;
}

/**
 * The id Microsoft Graph has as an application, in every tenant
 * (<https://learn.microsoft.com/en-us/graph/permissions-grant-via-msgraph>, step 1), by which a token
 * may name it as its audience.
 */
const GRAPH = '00000003-0000-0000-c000-000000000000';

/**
 * How `cloud` writes the v2.0 access tokens of `tenant` for an API that is registered there, for
 * `AccessTokens` (<https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference>).
 *
 * The `typ` of every token is `JWT`, an ID token's too. The client is in `azp`, the token's id in
 * `uti`, and the scopes in `scp`, one text cut at each space; a token of an application itself has no
 * `scp`, and its permissions in `roles`.
 *
 * **What tells one from an ID token** is `azpacr`, how the client proved itself, or `scp`. Neither is a
 * claim of an ID token
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/id-token-claims-reference>), and no policy
 * of a tenant writes either into one, as both are restricted
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/reference-claims-customization>). The
 * audience does not tell them apart: an API's v2.0 tokens name its client id in `aud`, as an ID token
 * does where one registration is both. So the audience an API names here is its client id, and not its
 * `api://` address.
 *
 * It is of one tenant, named by its id, and an API that takes the tokens of several names each with its
 * own keys. One named by a domain or one of the three words is refused as `bad_setting`: the document
 * of a domain names the id, and that of `common` and of `organizations` a template, `{tenantid}`, in
 * place of an issuer. A token for Microsoft Graph is refused whatever audience the API names: Graph's
 * have a form of their own, which others cannot check
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/access-tokens>, "Validate tokens").
 *
 * An API is given v1.0 tokens, of another issuer and with other claims, unless its registration sets
 * `requestedAccessTokenVersion` to `2` (the same page, "Token formats"). Those are refused here, by
 * their issuer.
 */
export function tokenForm(cloud: Cloud, tenant: Tenant): TokenForm {
    const issuer = cloud.issuer(tenant);
    if (issuer === undefined) {
        throw new Failure('bad_setting');
    }
    const graph = cloud.graph();
    return TokenForm.plain('azp', [{ claim: 'azpacr' }, { claim: 'scp' }], {
        id: 'uti',
        scopes: 'scp',
        issuer,
        neverFor: [GRAPH, graph, `${graph}/`],
    });
}
