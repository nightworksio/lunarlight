// A module of this package's own making, which answers the module's calls with the package's own
// code, as the module answers them with the Rust crate's: what the package hands over and how it
// reads the answers is then tested without a build of the module. Each request it is handed is kept.
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { type Instant, dateOf } from '@nightworksio/lunarlight-handoff';

import {
    AuthenticationResponse,
    Ceremony,
    type Configuration,
    CredentialRecord,
    Models,
    RegistrationResponse,
    StatusList,
    WebAuthnError,
} from '../src/index.ts';
import { beginAuthentication, beginRegistration } from '../src/ceremony.ts';
import { authenticate, register } from '../src/check.ts';
import { root } from '../src/root.ts';
import { readConfiguration } from '../src/settings.ts';
import { VERSION } from '../src/wasm.ts';

/** What the fake was asked, each request as it was handed over. */
export interface Fake {
    readonly versions: () => string;
    readonly webauthnConfiguration: (configuration: string) => void;
    readonly webauthnCeremony: (json: string) => string;
    readonly webauthnRecord: (json: string) => string;
    readonly webauthnBeginRegistration: (request: string, random: Uint8Array) => string;
    readonly webauthnBeginAuthentication: (request: string, random: Uint8Array) => string;
    readonly webauthnFinishRegistration: (request: string) => Promise<string>;
    readonly webauthnFinishAuthentication: (request: string) => Promise<string>;
    readonly asked: unknown[];
}

/** The module's error for `error`, which the package's own code threw. */
function failure(error: unknown): unknown {
    return error instanceof WebAuthnError
        ? Object.assign(new Error(error.message), { kind: error.kind, detail: {} })
        : error;
}

/** What `answer` gives, or the module's error for what it throws. */
function answering<T>(answer: () => T): T {
    try {
        return answer();
    } catch (error) {
        throw failure(error);
    }
}

/** The random bytes the module draws from: `drawn`, where it holds enough. */
function from(drawn: Uint8Array) {
    return (into: Uint8Array): void => {
        if (drawn.length < into.length) {
            throw new RangeError('too few');
        }
        into.set(drawn.subarray(0, into.length));
    };
}

/** The extensions as the module answers them, a list of bytes or `null`. */
function listed(extensions: Uint8Array | undefined): number[] | null {
    return extensions === undefined ? null : [...extensions];
}

/**
 * A module that answers with the package's own code. Its checks answer promises, as the package's
 * own do, where the module's answer at once: the package awaits either.
 */
export function fake(version: string = VERSION): Fake {
    const asked: unknown[] = [];
    const read = (request: string): unknown => {
        const parsed: unknown = JSON.parse(request);
        asked.push(parsed);
        return parsed;
    };
    return {
        asked,
        versions: () => JSON.stringify({ webauthn: version }),
        // What is read alone is no request: the vectors that reach each show it is asked.
        webauthnConfiguration(configuration) {
            answering(() => readConfiguration(configuration));
        },
        webauthnCeremony: (json) => answering(() => Ceremony.read(json).toJson()),
        webauthnRecord: (json) => answering(() => CredentialRecord.read(json).toJson()),
        webauthnBeginRegistration(request, random) {
            const { configuration, now, user, excluded } = read(request) as {
                configuration: string;
                now: Instant;
                user: { id: number[]; name: string; display_name: string };
                excluded: string[];
            };
            return answering(() => {
                const begun = beginRegistration(
                    readConfiguration(configuration),
                    dateOf(now),
                    {
                        id: Uint8Array.from(user.id),
                        name: user.name,
                        displayName: user.display_name,
                    },
                    excluded.map((record) => CredentialRecord.read(record)),
                    from(random),
                );
                return JSON.stringify({
                    options: begun.options(),
                    ceremony: begun.ceremony().toJson(),
                });
            });
        },
        webauthnBeginAuthentication(request, random) {
            const { configuration, now, allowed } = read(request) as {
                configuration: string;
                now: Instant;
                allowed: string[];
            };
            return answering(() => {
                const begun = beginAuthentication(
                    readConfiguration(configuration),
                    dateOf(now),
                    allowed.map((record) => CredentialRecord.read(record)),
                    from(random),
                );
                return JSON.stringify({
                    options: begun.options(),
                    ceremony: begun.ceremony().toJson(),
                });
            });
        },
        async webauthnFinishRegistration(request) {
            const { configuration, ceremony, response, now } = read(request) as {
                configuration: string;
                ceremony: string;
                response: string;
                now: Instant;
            };
            try {
                const done = await register(
                    readConfiguration(configuration),
                    verify,
                    Ceremony.read(ceremony),
                    RegistrationResponse.fromJson(response),
                    dateOf(now),
                );
                return JSON.stringify({
                    record: done.record.toJson(),
                    user_verified: done.userVerified,
                    extensions: listed(done.extensions),
                });
            } catch (error) {
                throw failure(error);
            }
        },
        async webauthnFinishAuthentication(request) {
            const { configuration, ceremony, response, record, now } = read(request) as {
                configuration: string;
                ceremony: string;
                response: string;
                record: string;
                now: Instant;
            };
            try {
                const done = await authenticate(
                    readConfiguration(configuration),
                    verify,
                    Ceremony.read(ceremony),
                    AuthenticationResponse.fromJson(response),
                    CredentialRecord.read(record),
                    dateOf(now),
                );
                return JSON.stringify({
                    record: done.record.toJson(),
                    user_verified: done.userVerified,
                    counter_regressed: done.counterRegressed,
                    extensions: listed(done.extensions),
                });
            } catch (error) {
                throw failure(error);
            }
        },
    };
}

/**
 * The settings a configuration's JSON gives, as a caller in TypeScript writes them: each member by
 * its name here, each root a certificate, and the status list and the models read, so that a relying party built of
 * them is one built of settings and not of JSON.
 */
export function configured(json: string): Configuration {
    const members = JSON.parse(json) as Readonly<Record<string, unknown>>;
    const settings: Record<string, unknown> = {};
    for (const [name, value] of Object.entries(members)) {
        const camel = name.replace(/_([a-z])/g, (_, letter: string) => letter.toUpperCase());
        settings[camel] =
            name === 'roots'
                ? Object.fromEntries(
                      Object.entries(value as Record<string, string[]>).map(([format, listed]) => [
                          format,
                          listed.map(root),
                      ]),
                  )
                : name === 'status_list'
                  ? StatusList.read(JSON.stringify(value))
                  : name === 'models'
                    ? Models.fromJson(JSON.stringify(value))
                    : value;
    }
    return settings as unknown as Configuration;
}
