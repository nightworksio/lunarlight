// A module of this package's own making, which answers the module's calls with the package's own
// code, as the module answers them with the Rust crate's: what the package hands over and how it
// reads the answers is then tested without a build of the module. Its code is a second load of the
// package, which no module is handed to, so it never answers through itself. Each request it is
// handed is kept.
import { type Holding, type Instant, dateOf } from '@nightworksio/lunarlight-handoff';
import { vi } from 'vitest';

import { VERSION } from '../src/wasm.ts';

vi.resetModules();
const own = await import('../src/index.ts');
const { Secret } = await import('@nightworksio/lunarlight-secret');
vi.resetModules();

/** What the fake was asked, each request as it was handed over. */
export interface Fake {
    readonly versions: () => string;
    readonly sessionDraw: (random: Uint8Array) => Holding;
    readonly sessionKey: (request: string, secrets: string[]) => string;
    readonly sessionStanding: (request: string) => string;
    readonly sessionCheck: (request: string, secrets: string[]) => string;
    readonly asked: unknown[];
}

interface Place {
    readonly secret: number;
}

/** What `answer` gives, as JSON, or the module's error for what the package's own code threw. */
function answering(answer: () => unknown): string {
    try {
        return JSON.stringify(answer());
    } catch (error) {
        throw error instanceof own.SessionError
            ? Object.assign(new Error(error.message), { kind: error.kind, detail: {} })
            : error;
    }
}

/** A module that carries sessions at `version`, this package's where none is given. */
export function fake(version: string = VERSION): Fake {
    const asked: unknown[] = [];
    const kept = (request: string): unknown => {
        const read: unknown = JSON.parse(request);
        asked.push(read);
        return read;
    };
    return {
        asked,
        versions: () => JSON.stringify({ session: version }),
        sessionDraw: (random) => {
            const key = { secrets: [] as string[] };
            const json = answering(() => {
                asked.push(random.length);
                const id = own.SessionId.draw((into) => {
                    if (random.length < into.length) {
                        throw new RangeError('too few');
                    }
                    into.set(random.subarray(0, into.length));
                });
                key.secrets.push(id.expose());
                return { id: { secret: 0 }, key: id.key().toString() };
            });
            return { json, secrets: key.secrets };
        },
        sessionKey: (request, secrets) =>
            answering(() => {
                const { presented, written } = kept(request) as {
                    presented?: Place;
                    written?: string;
                };
                const key =
                    presented === undefined
                        ? own.SessionKey.read(written ?? '')
                        : own.SessionKey.of(secrets[presented.secret] ?? '');
                return { key: key.toString() };
            }),
        sessionStanding: (request) =>
            answering(() => {
                const { created, seen, now, idle, absolute } = kept(request) as {
                    created: Instant;
                    seen: Instant;
                    now: Instant;
                    idle: number;
                    absolute: number;
                };
                const limits = own.Limits.of().idle(idle).absolute(absolute);
                return {
                    standing: limits.standing(dateOf(created), dateOf(seen), dateOf(now)),
                    left: limits.left(dateOf(created), dateOf(now)),
                };
            }),
        sessionCheck: (request, secrets) =>
            answering(() => {
                const { origins, method, site, origin, form } = kept(request) as {
                    origins: string[];
                    method: string;
                    site: string | string[] | null;
                    origin: string | string[] | null;
                    form?: { expected: Place; presented: Place | null };
                };
                const tokens =
                    form === undefined
                        ? undefined
                        : new own.Form(
                              new Secret(secrets[form.expected.secret] ?? ''),
                              form.presented === null
                                  ? null
                                  : (secrets[form.presented.secret] ?? ''),
                          );
                return { sent: own.CrossSite.of(origins).check(method, site, origin, tokens) };
            }),
    };
}
