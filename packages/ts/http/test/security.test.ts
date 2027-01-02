import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Base,
    Csp,
    HostName,
    Nonce,
    type OpenerPolicy,
    type Referrer,
    type ResourcePolicy,
    SecurityHeaders,
    type SecurityPart,
} from '../src/index.ts';

const strict = SecurityHeaders.strict();
const crate = tables('http')['SECURITY'] as {
    readonly DIRECTIVES: readonly string[];
    readonly OPENERS: readonly OpenerPolicy[];
    readonly PARTS: readonly SecurityPart[];
    readonly REFERRERS: readonly Referrer[];
    readonly RESOURCES: readonly ResourcePolicy[];
};

/** The headers written over TLS with no nonce, by their names. */
const over = (headers: SecurityHeaders): Record<string, string> =>
    Object.fromEntries(headers.write(true));

test('the strict set is written in order, and says HSTS over TLS alone', () => {
    const nonce = Nonce.of(new Uint8Array(16));
    const written = strict.write(true, nonce);
    expect(written).toEqual([
        ['content-security-policy', `${Csp.strict().write(nonce)}; frame-ancestors 'none'`],
        ['strict-transport-security', 'max-age=31536000'],
        ['x-content-type-options', 'nosniff'],
        ['referrer-policy', 'same-origin'],
        ['x-frame-options', 'DENY'],
    ]);
    expect(strict.write(false, nonce)).toEqual(
        written.filter(([name]) => name !== 'strict-transport-security'),
    );
});

test('each part of the crate’s left out takes what it wrote alone', () => {
    const whole = over(strict);
    const policy = Csp.strict().write();
    const left: Record<SecurityPart, Record<string, string | undefined>> = {
        csp: { 'content-security-policy': "frame-ancestors 'none'" },
        hsts: { 'strict-transport-security': undefined },
        nosniff: { 'x-content-type-options': undefined },
        referrer: { 'referrer-policy': undefined },
        framing: { 'content-security-policy': policy, 'x-frame-options': undefined },
        opener: {},
        resource: {},
        permissions: {},
        reporting: {},
    };
    expect(Object.keys(left)).toEqual(crate.PARTS);
    for (const part of crate.PARTS) {
        const expected = Object.entries({ ...whole, ...left[part] });
        expect(over(strict.without(part)), part).toEqual(
            Object.fromEntries(expected.filter(([, value]) => value !== undefined)),
        );
    }
    const none = crate.PARTS.reduce((headers, part) => headers.without(part), strict);
    expect(none.write(true)).toEqual([]);
    expect(over(strict)).toEqual(whole);
});

test('a policy and who may frame a page are one header', () => {
    const headers = strict.csp(Csp.empty().set('default-src', ['https']));
    const framed = (of: SecurityHeaders) => [
        over(of)['content-security-policy'],
        over(of)['x-frame-options'],
    ];
    const own = headers.framedByOwnPages();
    expect(framed(own)).toEqual(["default-src https:; frame-ancestors 'self'", 'SAMEORIGIN']);
    expect(framed(own.framedByNobody())).toEqual([
        "default-src https:; frame-ancestors 'none'",
        'DENY',
    ]);
    const hosts = [HostName.of('A.example'), HostName.of('b.example.')];
    const by = headers.framedBy(hosts);
    hosts.pop();
    expect(framed(by)).toEqual([
        'default-src https:; frame-ancestors a.example b.example',
        undefined,
    ]);
    const empty = strict.csp(Csp.empty()).without('framing');
    expect(framed(empty)).toEqual([undefined, undefined]);
});

test('HSTS is of a whole number of seconds, for a host or every host under it', () => {
    const hsts = (headers: SecurityHeaders) => over(headers)['strict-transport-security'];
    expect(hsts(strict.hsts(60))).toBe('max-age=60');
    expect(hsts(strict.hstsWithSubdomains(0))).toBe('max-age=0; includeSubDomains');
    expect(hsts(strict.hstsWithSubdomains(9).hsts(9))).toBe('max-age=9');
    for (const seconds of [-1, 0.5, Number.NaN]) {
        const refused = new RangeError('a max-age is a whole number of seconds');
        expect(() => strict.hsts(seconds)).toThrow(refused);
        expect(() => strict.hstsWithSubdomains(seconds)).toThrow(refused);
    }
});

test('a referrer policy is written by its name', () => {
    for (const referrer of crate.REFERRERS) {
        expect(over(strict.referrer(referrer))['referrer-policy']).toBe(referrer);
    }
});

/** The set with a part of each kind the strict set leaves to the caller. */
const full = () =>
    strict
        .opener('same-origin-allow-popups')
        .resource('same-site')
        .allowingNobody('camera')
        .allowingOwnOrigin('geolocation', [HostName.of('Maps.Example')])
        .allowingAnyone('fullscreen')
        .allowingOwnOrigin('payment')
        .reportingTo('csp', Base.endpoint('https://r.example/csp?a=b'))
        .reportingTo('default', Base.endpoint('https://r.example/all'));

test('the parts the strict set leaves to the caller follow its own', () => {
    const written = full().write(true);
    expect(written.map(([name]) => name)).toEqual([
        'content-security-policy',
        'strict-transport-security',
        'x-content-type-options',
        'referrer-policy',
        'x-frame-options',
        'cross-origin-opener-policy',
        'cross-origin-resource-policy',
        'permissions-policy',
        'reporting-endpoints',
    ]);
    const named = over(full());
    expect(named['cross-origin-opener-policy']).toBe('same-origin-allow-popups');
    expect(named['cross-origin-resource-policy']).toBe('same-site');
    expect(named['permissions-policy']).toBe(
        'camera=(), geolocation=(self "https://maps.example"), fullscreen=*, payment=(self)',
    );
    expect(named['reporting-endpoints']).toBe(
        'csp="https://r.example/csp?a=b", default="https://r.example/all"',
    );
    for (const part of ['opener', 'resource', 'permissions', 'reporting'] as const) {
        expect(full().without(part).write(true), part).toHaveLength(written.length - 1);
    }
    expect(
        full()
            .without('opener')
            .without('resource')
            .without('permissions')
            .without('reporting')
            .write(true),
    ).toEqual(strict.write(true));
});

test('a feature or a group said again keeps its place and takes the last', () => {
    const headers = over(
        strict
            .allowingAnyone('camera')
            .allowingNobody('usb')
            .allowingOwnOrigin('camera')
            .reportingTo('a', Base.endpoint('https://a.example/'))
            .reportingTo('b', Base.endpoint('https://b.example/'))
            .reportingTo('a', Base.endpoint('https://c.example/')),
    );
    expect(headers['permissions-policy']).toBe('camera=(self), usb=()');
    expect(headers['reporting-endpoints']).toBe('a="https://c.example/", b="https://b.example/"');
});

test('each opener and resource policy is written by its name', () => {
    expect(crate.OPENERS).toEqual([
        'same-origin',
        'same-origin-allow-popups',
        'noopener-allow-popups',
        'unsafe-none',
    ]);
    for (const opener of crate.OPENERS) {
        expect(over(strict.opener(opener))['cross-origin-opener-policy']).toBe(opener);
    }
    expect(crate.RESOURCES).toEqual(['same-origin', 'same-site', 'cross-origin']);
    for (const resource of crate.RESOURCES) {
        expect(over(strict.resource(resource))['cross-origin-resource-policy']).toBe(resource);
    }
});

test('a feature and a report group are held to the grammar of a key', () => {
    const refused = expect.objectContaining({
        kind: 'name',
        message: 'the name is empty or holds a character its header has no place for',
    }) as Error;
    for (const kept of ['camera', '*', 'a.b_c-d*0']) {
        expect(over(strict.allowingAnyone(kept))['permissions-policy']).toBe(`${kept}=*`);
    }
    for (const name of ['', 'Camera', '0a', '-a', 'a b', 'a=b', 'a,b']) {
        expect(() => strict.allowingNobody(name), name).toThrow(refused);
        expect(() => strict.reportingTo(name, Base.endpoint('https://r.example/')), name).toThrow(
            refused,
        );
    }
});

test('who may frame a page stands in for the policy’s own where it is said', () => {
    const csp = Csp.empty().set('frame-ancestors', ['self']).set('default-src', ['self']);
    const headers = strict.csp(csp);
    expect(over(headers)['content-security-policy']).toBe(
        "default-src 'self'; frame-ancestors 'none'",
    );
    const own = over(headers.without('framing'));
    expect(own['content-security-policy']).toBe("frame-ancestors 'self'; default-src 'self'");
    expect(own['x-frame-options']).toBeUndefined();
    expect(crate.DIRECTIVES).toContain('frame-ancestors');
});

test('a string a field writes is quoted, a quote and a backslash escaped', () => {
    const headers = strict.reportingTo('a', Base.endpoint('https://r.example/?a="b\\'));
    expect(over(headers)['reporting-endpoints']).toBe('a="https://r.example/?a=\\"b\\\\"');
});
