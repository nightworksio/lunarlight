// How the wasm build answers the vectors of each engine it carries. The build is described here as
// what its glue exports, so that what crosses into it is checked by the compiler, and everything is
// plain data, so the same answers run in Node and in workerd.
import { joined, lossy, lower } from '../shared/src/index.ts';
import { described, nest, nesting, repeat, repeated } from './nesting.ts';
import { type Answer, type Fields, type Places, fields, list, optional, text } from './vectors.ts';

/** A redactor of the module. Each answer is JSON. */
interface Redactor {
    text(text: string): string;
    taken(text: string): string[];
    scan(text: string): string;
    leftOut(): string;
    value(value: string): string;
    stream(longestLine?: number): {
        push(piece: Uint8Array): Uint8Array;
        finish(): Uint8Array;
        report(): string;
    };
}

/**
 * Values the module learns while the process runs. A secret is its text and its name, and a text
 * that was sent is JSON, with its secrets beside it.
 */
interface Learned {
    timed(clock: { now(): Date }): Learned;
    margin(seconds: number): Learned;
    retained(seconds: number): Learned;
    crowdedPast(many: number): Learned;
    spelled(): Learned;
    keep(value: string, name?: string, expires?: number): void;
    keepUntil(value: string, name: string | undefined, expires: number): void;
    sent(text: string, values: string[], names: Names, expires?: (number | undefined)[]): void;
    crowded(): number | undefined;
    many(): number;
    redactor(): Redactor;
}

/** The name of each secret handed beside a request, at its place, where it has one. */
type Names = (string | undefined)[];

/** What the module compares two values with. Both are JSON, and so is the answer. */
interface Alike {
    difference(held: string, taken: string): string;
}

/** A delivery the module verified. */
interface Verified {
    proven(): string;
}

/** What the module asks of a store, as JSON, and how it goes on once it is answered. */
interface Question {
    asks(): string;
    answer(answer: string): Question | undefined;
}

/**
 * An ID token the module checked. A build with `webhook-id-token` makes it the delivery it is taken
 * once as.
 */
interface IdToken {
    id(): string;
    verified?(): Verified;
}

/**
 * What the glue of the module exports, of the engines it was built with. Every credential a call
 * takes is handed beside its request, which names it by its place.
 */
export interface Engines {
    readonly versions?: () => string;
    readonly Redactor?: new (rules: string, values: string[], names: Names) => Redactor;
    readonly Learned?: new (
        rules: string,
        shortest: number,
        values: string[],
        names: Names,
    ) => Learned;
    readonly Gate?: new (values: string[]) => { finds(text: Uint8Array): boolean };
    readonly Alike?: new (uuids: boolean, hex: Uint32Array, moments: boolean) => Alike;
    readonly spellings?: (value: string, name: undefined, eitherCase: boolean) => string[];
    readonly holdsKey?: (keys: string, name: string) => boolean;
    readonly isReference?: (name: Uint8Array) => boolean;
    readonly detect?: (bytes: Uint8Array) => string | undefined;
    readonly readStatements?: (bytes: Uint8Array, options: string) => string;
    readonly verify?: (request: string, body: Uint8Array, secrets: string[]) => Verified;
    readonly verifyToken?: (request: string, secrets: string[]) => Verified;
    readonly openidCheck?: (request: string, secrets: string[]) => IdToken;
    readonly openidScreen?: (request: string, secrets: string[]) => string;
    readonly checkBotFramework?: (request: string, secrets: string[]) => IdToken;
    readonly botFrameworkEndorsement?: (jwks: string, channel: string) => string;
    readonly once?: (verified: Verified, until: number) => Question | undefined;
}

/** The engines whose vectors the module answers. */
export const ENGINES = ['openid', 'redact', 'statement', 'webhook'] as const;

/** An engine of the module. */
export type Engine = (typeof ENGINES)[number];

/** What `engines` answers for the vectors of `engine`. */
export function answering(engine: Engine, engines: Engines): Answer {
    const answers: Record<Engine, (input: Fields) => unknown> = {
        openid: (input) => accepted(engines, input),
        redact: (input) => redact(engines, input),
        statement: (input) => statement(engines, input),
        webhook: (input) => webhook(engines, input),
    };
    return answers[engine];
}

/**
 * The places a refusal of the module names beside its kind, as the vectors of `engine` expect them:
 * for openid and webhook, which time is refused, which the module says in its error's `detail`.
 */
export function placesOf(engine: Engine): Places {
    if (engine !== 'openid' && engine !== 'webhook') {
        return () => ({});
    }
    return (error) => {
        const { detail } = error as { readonly detail?: { readonly timing?: unknown } };
        return detail?.timing === undefined ? {} : { timing: detail.timing };
    };
}

/** `exported`, which the module has where it was built with its engine. */
function present<T>(exported: T | undefined): T {
    if (exported === undefined) {
        throw new TypeError('the module was built without this engine');
    }
    return exported;
}

/**
 * The milliseconds since 1970 of the time a vector writes in RFC 3339, cut down to whole ones, as a
 * `Date` reads it.
 */
function millis(written: unknown): number {
    return new Date(text(written)).getTime();
}

/** The time a vector writes in RFC 3339, as JSON hands an instant to the module. */
function instant(written: unknown): { readonly milliseconds: number } {
    return { milliseconds: millis(written) };
}

function json(answer: string): unknown {
    return JSON.parse(answer);
}

function redact(engines: Engines, input: Fields): unknown {
    if ('spell' in input) {
        const value = text(fields(input, ['spell'])['spell']);
        const spelled = present(engines.spellings);
        return {
            spellings: spelled(value, undefined, false),
            either_case: spelled(value, undefined, true),
        };
    }
    if ('reference' in input) {
        const name = text(fields(input, ['reference'])['reference']);
        return { is: present(engines.isReference)(new TextEncoder().encode(name)) };
    }
    if ('holds' in input) {
        const given = fields(input, ['keys', 'holds']);
        const keys = JSON.stringify(given['keys']);
        return { is: present(engines.holdsKey)(keys, text(given['holds'])) };
    }
    if ('alike' in input) {
        return compared(present(engines.Alike), fields(input, ['alike'])['alike']);
    }
    if ('gate' in input) {
        return gated(engines, input);
    }
    if ('learned' in input) {
        return learning(present(engines.Learned), input);
    }
    fields(input, [
        'rules',
        'text',
        'taken',
        'scan',
        'value',
        'nested',
        'repeated',
        'pieces',
        'longest_line',
        'lines',
        'left_out',
    ]);
    const Made = present(engines.Redactor);
    const redactor = new Made(...ruled(input['rules']));
    if ('left_out' in input) {
        return json(redactor.leftOut());
    }
    if ('value' in input) {
        return json(redactor.value(JSON.stringify(input['value'])));
    }
    const valued = (given: unknown) =>
        json(redactor.value(JSON.stringify(given))) as { value: unknown; report: unknown };
    if ('nested' in input) {
        const given = nesting(input['nested']);
        const { value, report } = valued(nest(given));
        return { nested: described(given, value), report };
    }
    if ('repeated' in input) {
        const { value, report } = valued(repeat(input['repeated']));
        return { repeated: repeated(value), report };
    }
    if ('text' in input) {
        return json(redactor.text(text(input['text'])));
    }
    if ('taken' in input) {
        const given = text(input['taken']);
        const { text: redacted } = json(redactor.text(given)) as { text: string };
        return { text: redacted, taken: redactor.taken(given) };
    }
    if ('scan' in input) {
        return json(redactor.scan(text(input['scan'])));
    }
    if ('pieces' in input) {
        const stream = redactor.stream(input['longest_line'] as number | undefined);
        const encoder = new TextEncoder();
        const out = list(input['pieces']).map((piece) => stream.push(encoder.encode(text(piece))));
        out.push(stream.finish());
        return { text: lossy(joined(out)), report: json(stream.report()) };
    }
    const said = (line: string) => (json(redactor.text(line)) as { text: string }).text;
    return list(input['lines'])
        .map(text)
        .filter((line) => said(line) !== line);
}

/** The secret `given` names, as the module reads one. */
function secretOf(given: unknown): {
    value: string;
    name: string | undefined;
    expires: number | undefined;
} {
    const { value, name, expires } = fields(given, ['value', 'name', 'expires']);
    return {
        value: text(value),
        name: optional(name),
        expires: expires === undefined ? undefined : millis(expires),
    };
}

/**
 * The rules `given`, none being what ships, as the module reads them: each value they know, and
 * each they hand, and the key they draw markers with, handed beside them, at the place the rules
 * name, with its name where it has one.
 */
function ruled(given: unknown): [string, string[], Names] {
    const rules: Record<string, unknown> = { ...fields(given ?? {}) };
    const values: string[] = [];
    const names: Names = [];
    if (rules['known'] !== undefined) {
        const plain: number[] = [];
        const replaced: { text: string; known: number[] }[] = [];
        for (const known of list(rules['known'])) {
            const { replacement, ...secret } = fields(known, ['value', 'name', 'replacement']);
            const { value, name } = secretOf(secret);
            names.push(name);
            const place = values.push(value) - 1;
            if (replacement === undefined) {
                plain.push(place);
            } else {
                replaced.push({ text: text(replacement), known: [place] });
            }
        }
        rules['known'] = plain;
        rules['replaced'] = replaced;
    }
    if (rules['handed'] !== undefined) {
        rules['handed'] = list(rules['handed']).map((value) => {
            names.push(undefined);
            return values.push(text(value)) - 1;
        });
    }
    if (rules['marker_key'] !== undefined) {
        names.push(undefined);
        rules['marker_key'] = values.push(text(rules['marker_key'])) - 1;
    }
    return [JSON.stringify(rules), values, names];
}

/**
 * The answer of each step to values the module learns as `input` says. Its clock is plain data the
 * steps set, as a host's clock is an object whose `now()` gives a `Date`.
 */
function learning(Made: NonNullable<Engines['Learned']>, input: Fields): unknown {
    const { rules, learned: given, steps } = fields(input, ['rules', 'learned', 'steps']);
    const { shortest, timed, margin, retained, many, spelled } = fields(given, [
        'shortest',
        'timed',
        'margin',
        'retained',
        'many',
        'spelled',
    ]);
    const [written, values, names] = ruled(rules);
    let learned = new Made(written, shortest as number, values, names);
    // A `timed` of `system` is the clock of the host, which the package hands over by itself.
    const isSystem = timed === 'system';
    const clock = timed === undefined || isSystem ? undefined : { at: new Date(text(timed)) };
    if (clock !== undefined) {
        learned = learned.timed({ now: () => clock.at });
    } else if (isSystem) {
        learned = learned.timed({ now: () => new Date() });
    }
    if (many !== undefined) {
        learned = learned.crowdedPast(many as number);
    }
    if (margin !== undefined) {
        learned = learned.margin(margin as number);
    }
    if (retained !== undefined) {
        learned = learned.retained(retained as number);
    }
    if (spelled === true) {
        learned = learned.spelled();
    }
    return list(steps).map((step) => {
        const [[what, held] = []] = Object.entries(fields(step));
        switch (what) {
            case 'keep': {
                const { value, name, expires } = secretOf(held);
                learned.keep(value, name, expires);
                return null;
            }
            case 'keep_until': {
                const { value, name } = secretOf(held);
                learned.keepUntil(value, name, millis(fields(held)['expires']));
                return null;
            }
            case 'sent': {
                const lent: string[] = [];
                const named: Names = [];
                const expiring: (number | undefined)[] = [];
                const pieces = list(held).map((piece) => {
                    const { plain, secret } = fields(piece, ['plain', 'secret']);
                    if (plain !== undefined) {
                        return { plain: text(plain) };
                    }
                    const { value, name, expires } = secretOf(secret);
                    named.push(name);
                    expiring.push(expires);
                    return { secret: lent.push(value) - 1 };
                });
                learned.sent(JSON.stringify(pieces), lent, named, expiring);
                return null;
            }
            case 'at':
                if (clock === undefined) {
                    throw new TypeError('a clock is set where there is none');
                }
                if (held === null) {
                    // Past the last instant there is, and read once.
                    clock.at = new Date(8_640_000_000_000_000);
                    return learned.crowded() ?? null;
                }
                clock.at = new Date(text(held));
                return null;
            case 'crowded':
                return learned.crowded() ?? null;
            case 'many':
                return learned.many();
            case 'text':
                return json(learned.redactor().text(text(held)));
            default:
                throw new TypeError(`${String(what)} is no step`);
        }
    });
}

/** What a gate of the secrets `input` gives answers: what it finds, or the text it let pass. */
function gated(engines: Engines, input: Fields): unknown {
    const { gate, rules, finds, checked, redacted } = fields(input, [
        'gate',
        'rules',
        'finds',
        'checked',
        'redacted',
    ]);
    const made = new (present(engines.Gate))(list(gate).map(text));
    const encoder = new TextEncoder();
    if (finds !== undefined) {
        return made.finds(encoder.encode(text(finds)));
    }
    const written =
        checked === undefined
            ? (
                  json(new (present(engines.Redactor))(...ruled(rules)).text(text(redacted))) as {
                      text: string;
                  }
              ).text
            : text(checked);
    if (made.finds(encoder.encode(written))) {
        throw Object.assign(new Error('the text holds a known secret'), { kind: 'leak' });
    }
    return { text: written };
}

/** The first difference of two values, as `given` compares them. */
function compared(Made: NonNullable<Engines['Alike']>, given: unknown): unknown {
    const { held, taken, fresh } = fields(given, ['held', 'taken', 'fresh']);
    const { uuids, moments, hex } =
        fresh === undefined ? {} : fields(fresh, ['uuids', 'moments', 'hex']);
    const lengths = hex === undefined ? [32] : list(hex).map(Number);
    const alike = new Made(uuids !== false, Uint32Array.from(lengths), moments !== false);
    return { difference: json(alike.difference(JSON.stringify(held), JSON.stringify(taken))) };
}

/** The bytes of base64 `written`. */
function decoded(written: string): Uint8Array {
    return Uint8Array.from(atob(written), (byte) => Number(byte.codePointAt(0)));
}

/**
 * A statement vector, whose file was read beside it and handed in as `bytes`, base64. A file that
 * reads as the format a vector names is also detected as it. A vector about options alone names no
 * file, and is answered with the message they are refused in, or `null` where they are taken.
 */
function statement(engines: Engines, input: Fields): unknown {
    const { op, format, bytes, year, limits } = fields(input, [
        'op',
        'format',
        'bytes',
        'year',
        'limits',
    ]);
    // `null` is a format left out, as every language reads it.
    const options = JSON.stringify({
        format: format === null ? null : optional(format),
        year: year ?? 0,
        limits,
    });
    if (op === 'options') {
        return refusal(present(engines.readStatements), options);
    }
    const file = decoded(text(bytes));
    if (op === 'detect') {
        return present(engines.detect)(file) ?? null;
    }
    const read = json(present(engines.readStatements)(file, options)) as {
        readonly statements: unknown;
        readonly checks: unknown;
    };
    if (format !== undefined && format !== null && present(engines.detect)(file) !== format) {
        throw new Error(`a file that reads as ${text(format)} is not detected as it`);
    }
    return op === 'read' ? read.statements : read.checks;
}

/**
 * The message the module refuses `options` with, which is of the kind `request`, or `null` where it
 * takes them: an empty file is read with them, and what it is refused for is not the options' doing.
 */
function refusal(readStatements: (bytes: Uint8Array, options: string) => string, options: string) {
    try {
        readStatements(new Uint8Array(), options);
    } catch (error) {
        const thrown = error as { readonly kind?: unknown; readonly message?: unknown } | null;
        if (thrown?.kind === undefined) {
            throw error;
        }
        if (thrown.kind === 'request') {
            return String(thrown.message);
        }
    }
    return null;
}

function webhook(engines: Engines, input: Fields): unknown {
    const { openid, id_token, bot_framework, endorsement, seen, body, body_base64, now, ...rest } =
        fields(input, [
            'vendor',
            'scheme',
            'headers',
            'body',
            'body_base64',
            'keys',
            'now',
            'tolerance',
            'most_signatures',
            'method',
            'url',
            'seen',
            'openid',
            'id_token',
            'bot_framework',
            'endorsement',
        ]);
    if (endorsement !== undefined) {
        // The ids of the keys of the set endorsed for the channel, and of those passed over.
        const { jwks, channel } = fields(endorsement, ['jwks', 'channel']);
        return json(present(engines.botFrameworkEndorsement)(JSON.stringify(jwks), text(channel)));
    }
    let verified: Verified;
    // Each credential is handed beside the request, which names it by its place.
    const secrets: string[] = [];
    const headers = carried(rest['headers'], secrets);
    if (id_token !== undefined) {
        verified = presented(idToken(engines, fields(id_token), now, secrets));
    } else if (bot_framework !== undefined) {
        const request = JSON.stringify({
            ...fields(bot_framework),
            headers,
            now: instant(now),
        });
        verified = presented(present(engines.checkBotFramework)(request, secrets));
    } else if (openid === undefined) {
        const bytes =
            body === undefined ? decoded(text(body_base64)) : new TextEncoder().encode(text(body));
        const keys = rest['keys'] === undefined ? undefined : keyed(rest['keys'], secrets);
        const request = JSON.stringify({ ...rest, headers, keys, now: instant(now) });
        verified = present(engines.verify)(request, bytes, secrets);
    } else {
        const request = JSON.stringify({ headers, now: instant(now), ...fields(openid) });
        verified = present(engines.verifyToken)(request, secrets);
    }
    if (seen === undefined) {
        return proven(verified);
    }
    const held = list(seen);
    let question = present(engines.once)(verified, millis(now));
    while (question !== undefined) {
        const { id } = json(question.asks()) as { readonly id: unknown };
        question = question.answer(JSON.stringify({ ok: !held.includes(id) }));
    }
    return proven(verified);
}

/** The id of the ID token a vector of openid presents, which the engine accepts. */
function accepted(engines: Engines, input: Fields): unknown {
    const { now, ...given } = fields(input);
    return { id: idToken(engines, given, now, []).id() };
}

/**
 * What the engine checks of the ID token `given` asks of, as of `now`, its credentials lent to
 * `secrets`: screened first, with no key, where the input asks, and refused by the screen where it
 * would be.
 */
function idToken(engines: Engines, given: Fields, now: unknown, secrets: string[]): IdToken {
    const { screen, jwks, ...asked } = given;
    const rules: Record<string, unknown> = { ...asked };
    for (const field of ['token', 'nonce', 'access_token', 'code']) {
        if (typeof rules[field] === 'string') {
            rules[field] = lend(rules[field], secrets);
        }
    }
    if (screen === true) {
        present(engines.openidScreen)(JSON.stringify({ ...rules, now: instant(now) }), secrets);
    }
    const request = JSON.stringify({ ...rules, jwks, now: instant(now) });
    return present(engines.openidCheck)(request, secrets);
}

/**
 * `token` as the delivery it is taken once as, which a build has where it carries
 * `webhook-id-token`. It is asked of the token, whose method reads it.
 */
function presented(token: IdToken): Verified {
    if (token.verified === undefined) {
        throw new TypeError('the module was built without webhook-id-token');
    }
    return token.verified();
}

/** The place of the text `value` in `secrets`, to which it is added. */
function lend(value: unknown, secrets: string[]): number {
    return secrets.push(text(value)) - 1;
}

/**
 * `headers` as the module reads them, each `Authorization` header's value, a credential, added to
 * `secrets` and written as the piece that names its place.
 */
function carried(headers: unknown, secrets: string[]): unknown {
    if (headers === undefined) {
        return undefined;
    }
    return list(headers).map((header): unknown => {
        if (!Array.isArray(header)) {
            return header;
        }
        const [name, value] = header as unknown[];
        const bearer = typeof name === 'string' && lower(name) === 'authorization';
        return bearer && typeof value === 'string'
            ? [name, [{ secret: lend(value, secrets) }]]
            : header;
    });
}

/** `keys`, each key's secret added to `secrets` and named by its place. */
function keyed(keys: unknown, secrets: string[]): unknown {
    return list(keys).map((key) => {
        const given: Record<string, unknown> = { ...fields(key) };
        if (typeof given['secret'] === 'string') {
            given['secret'] = lend(given['secret'], secrets);
        }
        return given;
    });
}

/** What a vector says was proven: how, of what and by which key, and not until when. */
function proven(verified: Verified): unknown {
    const { proof, id, key, digest } = json(verified.proven()) as Readonly<Record<string, unknown>>;
    return { proof, id, key, digest };
}
