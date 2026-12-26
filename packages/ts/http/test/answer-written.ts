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
    Csp,
    type Directive,
    HostName,
    Nonce,
    type Referrer,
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
    const named = fields(value, ['host', 'port', 'under', 'sha256']);
    if (named['sha256'] !== undefined) {
        return { sha256: hexBytes(named['sha256']) };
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

/** The headers a case of `security/write/` writes. */
function security(value: unknown): unknown {
    const input = fields(value, [
        'csp',
        'hsts',
        'referrer',
        'framing',
        'without',
        'nonce',
        'encrypted',
    ]);
    let headers = SecurityHeaders.strict();
    if (input['csp'] !== undefined) {
        let policy = Csp.empty();
        for (const directive of list(input['csp'])) {
            const [name, sources] = list(directive);
            policy = policy.set(text(name) as Directive, list(sources).map(source));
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
