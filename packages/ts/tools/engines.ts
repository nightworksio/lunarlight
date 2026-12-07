// How the wasm build answers the vectors of each engine it carries. The build is described here as
// what its glue exports, so that what crosses into it is checked by the compiler, and everything is
// plain data, so the same answers run in Node and in workerd.
import { described, nest, nesting, repeat, repeated } from './nesting.ts';
import { type Answer, type Fields, fields, list, optional, text } from './vectors.ts';

/** A redactor of the module. Each answer is JSON. */
interface Redactor {
    text(text: string): string;
    value(value: string): string;
    stream(longestLine?: number): {
        push(piece: Uint8Array): Uint8Array;
        finish(): Uint8Array;
        report(): string;
    };
}

/** What the module compares two values with. Both are JSON, and so is the answer. */
interface Alike {
    difference(held: string, taken: string): string;
}

/** A delivery the module verified. */
interface Verified {
    proven(): string;
}

/** What the glue of the module exports, of the engines it was built with. */
export interface Engines {
    readonly Redactor?: new (rules: string) => Redactor;
    readonly Gate?: new (secrets: string) => { finds(text: Uint8Array): boolean };
    readonly Alike?: new (uuids: boolean, hex: Uint32Array, moments: boolean) => Alike;
    readonly spellings?: (value: string, eitherCase: boolean) => string;
    readonly detect?: (bytes: Uint8Array) => string | undefined;
    readonly readStatements?: (bytes: Uint8Array, options: string) => string;
    readonly verify?: (request: string, body: Uint8Array) => Verified;
    readonly verifyToken?: (request: string) => Verified;
    readonly checkIdToken?: (request: string) => { verified(): Verified };
    readonly once?: (
        verified: Verified,
        seen: { insert(id: string): Promise<boolean> },
        until: string,
    ) => Promise<Verified>;
}

/** The engines whose vectors the module answers. */
export const ENGINES = ['redact', 'statement', 'webhook'] as const;

/** An engine of the module. */
export type Engine = (typeof ENGINES)[number];

/** What `engines` answers for the vectors of `engine`. */
export function answering(engine: Engine, engines: Engines): Answer {
    const answers: Record<Engine, (input: Fields) => unknown> = {
        redact: (input) => redact(engines, input),
        statement: (input) => statement(engines, input),
        webhook: (input) => webhook(engines, input),
    };
    return answers[engine];
}

/** `exported`, which the module has where it was built with its engine. */
function present<T>(exported: T | undefined): T {
    if (exported === undefined) {
        throw new TypeError('the module was built without this engine');
    }
    return exported;
}

function json(answer: string): unknown {
    return JSON.parse(answer);
}

function redact(engines: Engines, input: Fields): unknown {
    if ('spell' in input) {
        const value = text(fields(input, ['spell'])['spell']);
        const spelled = present(engines.spellings);
        return { spellings: json(spelled(value, false)), either_case: json(spelled(value, true)) };
    }
    if ('alike' in input) {
        return compared(present(engines.Alike), fields(input, ['alike'])['alike']);
    }
    if ('gate' in input) {
        return gated(engines, input);
    }
    fields(input, [
        'rules',
        'text',
        'value',
        'nested',
        'repeated',
        'pieces',
        'longest_line',
        'lines',
    ]);
    const Made = present(engines.Redactor);
    const redactor = new Made(JSON.stringify(input['rules'] ?? {}));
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
    if ('pieces' in input) {
        const stream = redactor.stream(input['longest_line'] as number | undefined);
        const encoder = new TextEncoder();
        const out = list(input['pieces']).map((piece) => stream.push(encoder.encode(text(piece))));
        out.push(stream.finish());
        const bytes = Uint8Array.from(out.flatMap((part) => Array.from(part)));
        return { text: new TextDecoder().decode(bytes), report: json(stream.report()) };
    }
    const said = (line: string) => (json(redactor.text(line)) as { text: string }).text;
    return list(input['lines'])
        .map(text)
        .filter((line) => said(line) !== line);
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
    const made = new (present(engines.Gate))(JSON.stringify(list(gate)));
    const encoder = new TextEncoder();
    if (finds !== undefined) {
        return made.finds(encoder.encode(text(finds)));
    }
    const written =
        checked === undefined
            ? (
                  json(
                      new (present(engines.Redactor))(JSON.stringify(rules ?? {})).text(
                          text(redacted),
                      ),
                  ) as { text: string }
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
    return Uint8Array.from(atob(written), (byte) => byte.charCodeAt(0));
}

/**
 * A statement vector, whose file was read beside it and handed in as `bytes`, base64. A file that
 * reads as the format a vector names is also detected as it.
 */
function statement(engines: Engines, input: Fields): unknown {
    const { op, format, bytes, year, ceilings } = fields(input, [
        'op',
        'format',
        'bytes',
        'year',
        'ceilings',
    ]);
    const file = decoded(text(bytes));
    if (op === 'detect') {
        return present(engines.detect)(file) ?? null;
    }
    const options = JSON.stringify({ format: optional(format), year: year ?? 0, ceilings });
    const read = json(present(engines.readStatements)(file, options)) as {
        readonly statements: unknown;
        readonly checks: unknown;
    };
    if (format !== undefined && present(engines.detect)(file) !== format) {
        throw new Error(`a file that reads as ${text(format)} is not detected as it`);
    }
    return op === 'read' ? read.statements : read.checks;
}

async function webhook(engines: Engines, input: Fields): Promise<unknown> {
    const { openid, id_token, seen, body, body_base64, now, ...rest } = fields(input, [
        'vendor',
        'scheme',
        'headers',
        'body',
        'body_base64',
        'keys',
        'now',
        'method',
        'url',
        'seen',
        'openid',
        'id_token',
    ]);
    const verified =
        id_token !== undefined
            ? present(engines.checkIdToken)(JSON.stringify({ ...fields(id_token), now })).verified()
            : openid === undefined
              ? present(engines.verify)(
                    JSON.stringify({ ...rest, now }),
                    body === undefined
                        ? decoded(text(body_base64))
                        : new TextEncoder().encode(text(body)),
                )
              : present(engines.verifyToken)(
                    JSON.stringify({ headers: rest['headers'], now, ...fields(openid) }),
                );
    if (seen === undefined) {
        return proven(verified);
    }
    const held = list(seen);
    const kept = await present(engines.once)(
        verified,
        { insert: (id) => Promise.resolve(!held.includes(id)) },
        text(now),
    );
    return proven(kept);
}

/** What a vector says was proven: the proof and the id, and not until when. */
function proven(verified: Verified): unknown {
    const { proof, id } = json(verified.proven()) as {
        readonly proof: unknown;
        readonly id: unknown;
    };
    return { proof, id };
}
