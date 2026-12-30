// What this package answers for a vector of `vectors/http/security/`, `quota/` and `retirement/`, as
// the Rust crate's `tests/vectors.rs` describes each: what a server writes beside a body.

import {
    type Fields,
    fields,
    hexBytes,
    list,
    number,
    optional,
    text,
} from '../../tools/vectors.ts';
import {
    Base,
    Csp,
    type Directive,
    HostName,
    Nonce,
    type OpenerPolicy,
    type Referrer,
    type ResourcePolicy,
    Retirement,
    SecurityHeaders,
    type SecurityPart,
    type Source,
    quotaPolicies,
    quotaStandings,
} from '../src/index.ts';

/** The source a case writes: a word as it is, or an object of what it names. */
function source(value: unknown): Source {
    if (typeof value === 'string') {
        return value as Source;
    }
    const named = fields(value, ['host', 'port', 'under', 'sha256', 'sha384', 'sha512']);
    if (named['sha256'] !== undefined) {
        return { sha256: hexBytes(named['sha256']) };
    }
    if (named['sha384'] !== undefined) {
        return { sha384: hexBytes(named['sha384']) };
    }
    if (named['sha512'] !== undefined) {
        return { sha512: hexBytes(named['sha512']) };
    }
    if (named['under'] !== undefined) {
        return { under: HostName.of(text(named['under'])) };
    }
    const host = HostName.of(text(named['host']));
    return named['port'] === undefined ? { host } : { host, port: number(named['port']) };
}

/** `headers` framed as a case says: by nobody, by `self` or by hosts. */
function framed(headers: SecurityHeaders, framing: readonly unknown[]): SecurityHeaders {
    if (framing.length === 0) {
        return headers.framedByNobody();
    }
    if (framing[0] === 'self') {
        return headers.framedByOwnPages();
    }
    return headers.framedBy(
        framing.map((host) => HostName.of(text(fields(host, ['host'])['host']))),
    );
}

/**
 * `policy` with the directive `name` of `values`: one of a policy's directives and its sources, or
 * one that says what a page asks over TLS, its Trusted Types or where it reports, and the names it
 * holds.
 */
function directive(policy: Csp, name: string, values: readonly unknown[]): Csp {
    switch (name) {
        case 'upgrade-insecure-requests':
            return policy.upgradingInsecureRequests();
        case 'require-trusted-types-for':
            return policy.requiringTrustedTypes();
        case 'trusted-types':
            return policy.trustedTypes(values.map(text));
        case 'report-to': {
            const [group] = values;
            return policy.reportTo(text(group));
        }
        default:
            return policy.set(name as Directive, values.map(source));
    }
}

/** `headers` with `feature` used as `allowlist` says: `*`, or nobody, or `self` and hosts. */
function allowing(headers: SecurityHeaders, feature: string, allowlist: unknown): SecurityHeaders {
    if (allowlist === '*') {
        return headers.allowingAnyone(feature);
    }
    const [own, ...hosts] = list(allowlist);
    if (own === undefined) {
        return headers.allowingNobody(feature);
    }
    if (own !== 'self') {
        throw new TypeError("a feature's own origin is listed first");
    }
    return headers.allowingOwnOrigin(
        feature,
        hosts.map((host) => HostName.of(text(host))),
    );
}

/** The headers a case of `security/write/` writes. */
function security(value: unknown): unknown {
    const input = fields(value, [
        'csp',
        'hsts',
        'referrer',
        'framing',
        'opener',
        'resource',
        'permissions',
        'reporting',
        'without',
        'nonce',
        'encrypted',
    ]);
    let headers = SecurityHeaders.strict();
    if (input['csp'] !== undefined) {
        let policy = Csp.empty();
        for (const named of list(input['csp'])) {
            const [name, values] = list(named);
            policy = directive(policy, text(name), list(values));
        }
        headers = headers.csp(policy);
    }
    if (input['hsts'] !== undefined) {
        const hsts = fields(input['hsts'], ['max_age', 'subdomains']);
        const seconds = number(hsts['max_age']);
        headers =
            hsts['subdomains'] === true
                ? headers.hstsWithSubdomains(seconds)
                : headers.hsts(seconds);
    }
    if (input['referrer'] !== undefined) {
        headers = headers.referrer(text(input['referrer']) as Referrer);
    }
    if (input['framing'] !== undefined) {
        headers = framed(headers, list(input['framing']));
    }
    if (input['opener'] !== undefined) {
        headers = headers.opener(text(input['opener']) as OpenerPolicy);
    }
    if (input['resource'] !== undefined) {
        headers = headers.resource(text(input['resource']) as ResourcePolicy);
    }
    for (const permission of list(input['permissions'] ?? [])) {
        const [feature, allowlist] = list(permission);
        headers = allowing(headers, text(feature), allowlist);
    }
    for (const endpoint of list(input['reporting'] ?? [])) {
        const [group, url] = list(endpoint);
        headers = headers.reportingTo(text(group), Base.endpoint(text(url)));
    }
    for (const part of list(input['without'] ?? [])) {
        headers = headers.without(text(part) as SecurityPart);
    }
    const nonce = input['nonce'] === undefined ? undefined : Nonce.of(hexBytes(input['nonce']));
    return headers.write(input['encrypted'] === true, nonce);
}

/** The field a case of `quota/` writes. */
function quota(path: string, value: unknown): string | null {
    const limits = list(value).map((limit) => {
        const { name, count, window } = fields(limit, ['name', 'count', 'window']);
        const held = window === undefined ? {} : { window: number(window) };
        return { name: text(name), count: number(count), ...held };
    });
    const field = path.startsWith('quota/policy/')
        ? quotaPolicies(limits.map(({ count, ...limit }) => ({ ...limit, quota: count })))
        : quotaStandings(limits.map(({ count, ...limit }) => ({ ...limit, left: count })));
    return field ?? null;
}

/** The headers a case of `retirement/write/` writes. */
function retirement(value: unknown): unknown {
    const input = fields(value, ['since', 'sunset', 'successor', 'documentation']);
    let route = Retirement.read(text(input['since']), optional(input['sunset']));
    const successor = optional(input['successor']);
    if (successor !== undefined) {
        route = route.followedBy(successor);
    }
    const documentation = optional(input['documentation']);
    if (documentation !== undefined) {
        route = route.explainedAt(documentation);
    }
    return route.write();
}

/** What a case of one of the three answers. */
export function written(input: Fields): unknown {
    if (input['security'] !== undefined) {
        return security(fields(input, ['case', 'security'])['security']);
    }
    if (input['retirement'] !== undefined) {
        return retirement(fields(input, ['case', 'retirement'])['retirement']);
    }
    return quota(text(input['case']), fields(input, ['case', 'limits'])['limits']);
}
