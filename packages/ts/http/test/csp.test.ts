import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Csp, HostName, Nonce, type Source } from '../src/index.ts';

const zeros = Nonce.of(new Uint8Array(16));

/** What `script-src` of `source` alone is written as. */
const one = (source: Source): string => Csp.empty().set('script-src', [source]).write(zeros);

test('each source is written as the standard writes it', () => {
    const cdn = HostName.of('CDN.Example.');
    const written: readonly (readonly [Source, string])[] = [
        ['self', "'self'"],
        ['https', 'https:'],
        ['data', 'data:'],
        ['blob', 'blob:'],
        ['nonce', "'nonce-AAAAAAAAAAAAAAAAAAAAAA=='"],
        ['strict-dynamic', "'strict-dynamic'"],
        ['wasm-unsafe-eval', "'wasm-unsafe-eval'"],
        ['unsafe-inline', "'unsafe-inline'"],
        ['unsafe-eval', "'unsafe-eval'"],
        [{ host: cdn }, 'cdn.example'],
        [{ host: cdn, port: 8443 }, 'cdn.example:8443'],
        [{ under: cdn }, '*.cdn.example'],
        [{ sha256: new Uint8Array(32) }, "'sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='"],
        [
            { sha384: new Uint8Array(48) },
            "'sha384-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'",
        ],
        [
            { sha512: new Uint8Array(64) },
            "'sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=='",
        ],
    ];
    for (const [source, expected] of written) {
        expect(one(source)).toBe(`script-src ${expected}`);
    }
});

test('a port and a digest that are none are refused as they are set', () => {
    const host = HostName.of('a.example');
    expect(one({ host, port: 0 })).toBe('script-src a.example:0');
    expect(one({ host, port: 65_535 })).toBe('script-src a.example:65535');
    for (const port of [-1, 65_536, 1.5, Number.NaN]) {
        expect(() => one({ host, port }), String(port)).toThrow(
            new RangeError('a port is a whole number up to 65535'),
        );
    }
    for (const length of [0, 31, 33]) {
        expect(() => one({ sha256: new Uint8Array(length) })).toThrow(
            new RangeError('a SHA-256 digest is 32 bytes'),
        );
    }
    for (const length of [32, 47, 49]) {
        expect(() => one({ sha384: new Uint8Array(length) })).toThrow(
            new RangeError('a SHA-384 digest is 48 bytes'),
        );
    }
    for (const length of [48, 63, 65]) {
        expect(() => one({ sha512: new Uint8Array(length) })).toThrow(
            new RangeError('a SHA-512 digest is 64 bytes'),
        );
    }
});

test('what a page asks over TLS, its Trusted Types and where it reports follow the directives', () => {
    const policy = Csp.empty()
        .reportTo('csp-endpoint')
        .trustedTypes(['dompurify', 'Lit#html=1_/@.%'])
        .requiringTrustedTypes()
        .upgradingInsecureRequests()
        .set('default-src', ['self']);
    expect(policy.write()).toBe(
        "default-src 'self'; upgrade-insecure-requests; require-trusted-types-for 'script'; trusted-types dompurify Lit#html=1_/@.%; report-to csp-endpoint",
    );
    expect(Csp.empty().trustedTypes([]).write()).toBe("trusted-types 'none'");
    expect(Csp.empty().upgradingInsecureRequests().write()).toBe('upgrade-insecure-requests');
    expect(Csp.empty().requiringTrustedTypes().write()).toBe("require-trusted-types-for 'script'");
    expect(Csp.empty().reportTo('a').reportTo('b').write()).toBe('report-to b');
    expect(policy.without('default-src').set('img-src', []).write()).toBe(
        "img-src 'none'; upgrade-insecure-requests; require-trusted-types-for 'script'; trusted-types dompurify Lit#html=1_/@.%; report-to csp-endpoint",
    );
    expect(Csp.empty().set('frame-ancestors', ['self']).write()).toBe("frame-ancestors 'self'");
});

test('a name is held to its grammar', () => {
    const refused = expect.objectContaining({
        kind: 'name',
        message: 'the name is empty or holds a character its header has no place for',
    }) as Error;
    for (const kept of ['a', '*', 'csp-endpoint', 'a.b_c-d*0', '*a']) {
        expect(Csp.empty().reportTo(kept).write()).toBe(`report-to ${kept}`);
    }
    for (const name of ['', 'A', '0a', '-a', '_a', '.a', 'a b', 'a;b', 'a,b', 'aB', 'é']) {
        expect(() => Csp.empty().reportTo(name), name).toThrow(refused);
    }
    for (const kept of ['a', 'A', '0', 'dompurify', '-#=_/@.%', 'Lit#html']) {
        expect(Csp.empty().trustedTypes([kept]).write()).toBe(`trusted-types ${kept}`);
    }
    for (const name of ['', 'a b', 'a;b', 'a,b', "'none'", '*', 'a\tb', 'é']) {
        expect(() => Csp.empty().trustedTypes(['a', name]), name).toThrow(refused);
    }
});

test('a nonce the answer does not have is left out', () => {
    const policy = Csp.empty().set('script-src', ['self', 'nonce']).set('style-src', ['nonce']);
    expect(policy.write()).toBe("script-src 'self'; style-src 'none'");
});

test('a directive set again keeps its place, one left out is gone, and no policy is changed', () => {
    const first = Csp.empty().set('default-src', ['self']).set('img-src', ['data']);
    const again = first.set('default-src', []);
    expect(again.write()).toBe("default-src 'none'; img-src data:");
    expect(again.without('default-src').write()).toBe('img-src data:');
    expect(first.write()).toBe("default-src 'self'; img-src data:");
    expect(Csp.empty().write()).toBe('');
});

test('a list of sources changed after it was set changes no policy', () => {
    const sources: Source[] = ['self'];
    const policy = Csp.empty().set('img-src', sources);
    sources.push('data');
    expect(policy.write()).toBe("img-src 'self'");
});

test('the strict policy lets in what is its own and a nonce', () => {
    expect(Csp.strict().write(zeros)).toBe(
        "default-src 'self'; script-src 'self' 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='; style-src 'self' 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='; object-src 'none'; base-uri 'none'; form-action 'self'",
    );
});

test('a nonce is 16 bytes, shown as its redaction and exposed as it is', () => {
    const nonce = Nonce.of(new Uint8Array(16).fill(0xff));
    expect(nonce.expose()).toBe('/////////////////////w==');
    expect([String(nonce), JSON.stringify(nonce), inspect(nonce)]).toEqual([
        '[REDACTED]',
        '"[REDACTED]"',
        '[REDACTED]',
    ]);
    for (const length of [0, 15, 17]) {
        expect(() => Nonce.of(new Uint8Array(length))).toThrow(
            new RangeError('a nonce is made of 16 random bytes'),
        );
    }
});
