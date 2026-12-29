// What the cases of the services most callers ask answer, under `vendors/`: their addresses.

import { type Fields, fields, optional, text } from '../../tools/vectors.ts';
import { WellKnown } from '../src/index.ts';
import { forge, google, microsoft } from '../src/vendors.ts';

/** The cloud `input` names. */
export function cloudOf(input: Fields): microsoft.Cloud {
    return microsoft.Cloud.ALL.find((one) => one.name === input['cloud']) ?? microsoft.Cloud.PUBLIC;
}

export function endpoints(input: Fields): unknown {
    fields(input, ['cloud', 'tenant']);
    const cloud = cloudOf(input);
    const of = microsoft.Tenant.of(text(input['tenant']));
    return {
        login: cloud.login(),
        graph: cloud.graph(),
        federation_audience: cloud.federationAudience(),
        token: cloud.tokenUrl(of),
        authorize: cloud.authorizeUrl(of),
        openid_configuration: cloud.openidConfiguration(of),
        issuer: cloud.issuer(of) ?? null,
    };
}

export function tenant(input: Fields): unknown {
    fields(input, ['tenant']);
    const of = microsoft.Tenant.of(text(input['tenant']));
    return { kind: of.kind, one: of.isOne() };
}

export function scope(input: Fields): unknown {
    fields(input, ['resource']);
    return microsoft.defaultScope(text(input['resource']));
}

export function table(input: Fields): unknown {
    fields(input, []);
    return {
        token_url: google.TOKEN_URL,
        issuer: google.ISSUER,
        id_token_issuers: google.ID_TOKEN_ISSUERS,
        lifetime: google.LIFETIME,
        sts_token_url: google.STS_TOKEN_URL,
        openid_configuration: WellKnown.OPENID_CONFIGURATION.url(google.ISSUER),
    };
}

export function audience(input: Fields): unknown {
    fields(input, ['provider']);
    return google.workloadAudience(text(input['provider']));
}

export function forgeEndpoints(input: Fields): unknown {
    fields(input, ['forge', 'base']);
    const named = text(input['forge']) as forge.Forge;
    const base = optional(input['base']);
    const instance =
        base === undefined ? forge.Instance.public(named) : forge.Instance.at(named, base);
    return {
        base: instance.base,
        authorize: instance.authorizeUrl(),
        token: instance.tokenUrl(),
        issuer: instance.issuer() ?? null,
        device: instance.deviceAuthorizationUrl() ?? null,
        revocation: instance.revocationUrl() ?? null,
        token_info: instance.tokenInfoUrl() ?? null,
    };
}
