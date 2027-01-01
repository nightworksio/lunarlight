// A module of this package's own making, which answers the module's calls with the package's own
// code, as the module answers them with the Rust crate's: what the package hands over and how it
// reads the answers is then tested without a build of the module. Its code is a second load of the
// package, which no module is handed to, so it never answers through itself. Each request it is
// handed is kept.
import type { Holding } from '@nightworksio/lunarlight-handoff';
import { vi } from 'vitest';

import { VERSION } from '../src/wasm.ts';

vi.resetModules();
const own = await import('../src/index.ts');
const { Jwk, PrivateKey } = await import('@nightworksio/lunarlight-crypto');
const { Secret } = await import('@nightworksio/lunarlight-secret');
const { StoppedClock } = await import('@nightworksio/lunarlight-clock');
vi.resetModules();

/** What the fake was asked, each request as it was handed over. */
export interface Fake {
    readonly versions: () => string;
    readonly tokenMint: (
        request: string,
        random: Uint8Array,
        secrets: string[],
    ) => Promise<Holding>;
    readonly tokenRead: (request: string, secrets: string[]) => Promise<string>;
    readonly tokenRandom: (random: Uint8Array) => Holding;
    readonly tokenHash: (request: string, secrets: string[]) => string;
    readonly codeMint: (request: string, random: Uint8Array, secrets: string[]) => Promise<Holding>;
    readonly codeKept: (request: string, secrets: string[]) => Promise<string>;
    readonly codeHolds: (request: string, secrets: string[]) => Promise<string>;
    readonly totpCode: (request: string, secrets: string[]) => Promise<string>;
    readonly totpCheck: (request: string, secrets: string[]) => Promise<string>;
    readonly asked: unknown[];
}

interface Place {
    readonly secret: number;
}

interface Named {
    readonly id: string;
    readonly jwk?: Place;
    readonly pem?: Place;
}

interface Coding {
    readonly key: Place;
    readonly digits: number;
    readonly purpose: string;
    readonly subject: string;
    readonly code?: Place;
    readonly kept?: string;
    readonly presented?: Place;
}

interface Totping {
    readonly secret: Place;
    readonly digits: number;
    readonly step?: number;
    readonly now?: number;
    readonly presented?: Place;
    readonly after?: number;
}

/** The TOTP secret `totping` names among `secrets`. */
function totp(totping: Totping, secrets: readonly string[]) {
    return own.Totp.fromBase32(secrets[totping.secret.secret] ?? '').digits(totping.digits);
}

/** The random bytes the module draws from: `drawn`, in order, while it holds enough. */
function from(drawn: Uint8Array) {
    let left = drawn;
    return (into: Uint8Array): void => {
        if (left.length < into.length) {
            throw new RangeError('too few');
        }
        into.set(left.subarray(0, into.length));
        left = left.subarray(into.length);
    };
}

/** The module's error for `error`, which the package's own code threw. */
function failure(error: unknown): unknown {
    return error instanceof own.TokenError
        ? Object.assign(new Error(error.message), { kind: error.kind, detail: {} })
        : error;
}

/** What `answer` gives, as JSON, or the module's error for what the package's own code threw. */
async function answering(answer: () => Promise<unknown>): Promise<string> {
    try {
        return JSON.stringify(await answer());
    } catch (error) {
        throw failure(error);
    }
}

/**
 * What `answer` gives, the credential at `field` handed beside its JSON as the module hands one,
 * or the module's error for what the package's own code threw.
 */
async function holding(
    answer: () => Promise<Record<string, unknown>>,
    field: string,
): Promise<Holding> {
    try {
        return held(await answer(), field);
    } catch (error) {
        throw failure(error);
    }
}

/** `fields`, the credential at `field` beside the JSON, which names it by its place. */
function held(fields: Record<string, unknown>, field: string): Holding {
    return {
        json: JSON.stringify({ ...fields, [field]: { secret: 0 } }),
        secrets: [String(fields[field])],
    };
}

/** The second `at` is, as the module writes it. */
const second = (at: Date): number => at.getTime() / 1000;

/** `key`, where there is one; the module's refusal of the request where there is none. */
function some<T>(key: T | undefined): T {
    if (key === undefined) {
        throw Object.assign(new Error('a key is no key of its kind'), { kind: 'request' });
    }
    return key;
}

/** The codes `coding` names among `secrets`. */
function codes(coding: Coding, secrets: readonly string[]) {
    const shared = some(Jwk.read(secrets[coding.key.secret] ?? '').shared());
    return own.Codes.of(shared).digits(coding.digits);
}

/** A module that carries the tokens at `version`, this package's where none is given. */
export function fake(version: string = VERSION): Fake {
    const asked: unknown[] = [];
    return {
        asked,
        versions: () => JSON.stringify({ token: version }),
        tokenMint: (request, random, secrets) =>
            holding(async () => {
                asked.push(JSON.parse(request));
                const { signing, purpose, lasts, subject, issuer, audience, now } = JSON.parse(
                    request,
                ) as {
                    signing: Named;
                    purpose: string;
                    lasts: number;
                    subject?: string;
                    issuer?: string;
                    audience?: string;
                    now: number;
                };
                const pem = signing.pem;
                const key =
                    pem === undefined
                        ? own.Signing.hmac(
                              signing.id,
                              some(Jwk.read(secrets[signing.jwk?.secret ?? 0] ?? '').shared()),
                          )
                        : own.Signing.ed25519(
                              signing.id,
                              PrivateKey.fromPem(new Secret(secrets[pem.secret] ?? '')),
                          );
                const minted = await key.mint(
                    new StoppedClock(new Date(now)),
                    { purpose, lasts, subject, issuer, audience },
                    from(random),
                );
                return {
                    token: minted.token.expose(),
                    hash: minted.hash.toString(),
                    issued: second(minted.issued),
                    expires: second(minted.expires),
                };
            }, 'token'),
        tokenRead: (request, secrets) =>
            answering(async () => {
                asked.push(JSON.parse(request));
                const { keys, purpose, leeway, issuer, audience, now, token } = JSON.parse(
                    request,
                ) as {
                    keys: Named[];
                    purpose: string;
                    leeway: number;
                    issuer?: string;
                    audience?: string;
                    now: number;
                    token: Place;
                };
                let held = own.Keys.none();
                for (const { id, jwk } of keys) {
                    const key = Jwk.read(secrets[jwk?.secret ?? 0] ?? '');
                    const shared = key.shared();
                    held =
                        shared === undefined
                            ? held.ed25519(id, some(key.public()))
                            : held.hmac(id, shared);
                }
                const claims = await held.read(
                    new StoppedClock(new Date(now)),
                    secrets[token.secret] ?? '',
                    { purpose, leeway, issuer, audience },
                );
                return {
                    key_id: claims.keyId,
                    purpose: claims.purpose,
                    issued: second(claims.issued),
                    expires: second(claims.expires),
                    subject: claims.subject ?? null,
                    issuer: claims.issuer ?? null,
                    hash: claims.hash().toString(),
                    until: second(claims.spend.until),
                };
            }),
        tokenRandom: (random) => {
            try {
                const token = own.Token.random(from(random));
                return held({ token: token.expose(), hash: token.hash().toString() }, 'token');
            } catch (error) {
                throw failure(error);
            }
        },
        tokenHash: (request, secrets) => {
            const hashing = JSON.parse(request) as { token: Place; written?: string };
            asked.push(hashing);
            const token = secrets[hashing.token.secret] ?? '';
            return JSON.stringify(
                hashing.written === undefined
                    ? own.Hash.of(token).toString()
                    : own.Hash.read(hashing.written).holds(token),
            );
        },
        codeMint: (request, random, secrets) =>
            holding(async () => {
                const coding = JSON.parse(request) as Coding;
                asked.push(coding);
                const minted = await codes(coding, secrets).mint(
                    coding.purpose,
                    coding.subject,
                    from(random),
                );
                return { code: minted.code.expose(), kept: minted.kept.toString() };
            }, 'code'),
        codeKept: (request, secrets) =>
            answering(async () => {
                const coding = JSON.parse(request) as Coding;
                asked.push(coding);
                const code = secrets[coding.code?.secret ?? 0] ?? '';
                const kept = await codes(coding, secrets).kept(
                    coding.purpose,
                    coding.subject,
                    code,
                );
                return kept.toString();
            }),
        codeHolds: (request, secrets) =>
            answering(async () => {
                const coding = JSON.parse(request) as Coding;
                asked.push(coding);
                return codes(coding, secrets).holds(
                    own.KeptCode.read(coding.kept ?? ''),
                    coding.purpose,
                    coding.subject,
                    secrets[coding.presented?.secret ?? 0] ?? '',
                );
            }),
        totpCode: async (request, secrets) => {
            try {
                const totping = JSON.parse(request) as Totping;
                asked.push(totping);
                // A step left out is no request; any other that is no step the package refuses as
                // `bad_step`, as the bridge does.
                if (totping.step === undefined) {
                    throw Object.assign(new Error('the request names no step'), {
                        kind: 'request',
                    });
                }
                return (await totp(totping, secrets).code(totping.step)).expose();
            } catch (error) {
                throw failure(error);
            }
        },
        totpCheck: (request, secrets) =>
            answering(async () => {
                const totping = JSON.parse(request) as Totping;
                asked.push(totping);
                const held = await totp(totping, secrets).check(
                    new StoppedClock(new Date(totping.now ?? 0)),
                    secrets[totping.presented?.secret ?? 0] ?? '',
                    totping.after,
                );
                return held ?? null;
            }),
    };
}
