import { described, nest, nesting, repeat, repeated, same } from '../../tools/nesting.ts';
import { type Fields, fields, list, optional, sorted, text } from '../../tools/vectors.ts';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import {
    type Checksum,
    type KeySet,
    type Keys,
    type Options,
    type Report,
    type Shape,
    Alike,
    CHECKSUMS,
    Gate,
    Learned,
    Redactor,
    holdsKey,
    segmentAfter,
    reference,
    spellings,
    spellingsInEitherCase,
} from '../src/index.ts';
import { together } from './texts.ts';

const bytes = (given: string) => new TextEncoder().encode(given);
const SETS: readonly unknown[] = ['credentials', 'private_content', 'settings'];

/** What this package answers for the `input` of a vector, and what it checks beside the answer. */
export function answer(input: Fields): unknown {
    if ('spell' in input) {
        fields(input, ['spell']);
        const secret = new Secret(text(input['spell']));
        const exposed = (secrets: readonly Secret[]) => secrets.map((one) => one.expose());
        return {
            spellings: exposed(spellings(secret)),
            either_case: exposed(spellingsInEitherCase(secret)),
        };
    }
    if ('reference' in input) {
        return { is: reference.isReference(text(fields(input, ['reference'])['reference'])) };
    }
    if ('holds' in input) {
        const given = fields(input, ['keys', 'holds']);
        return { is: holdsKey(keys(fields(given['keys'])), text(given['holds'])) };
    }
    if ('gate' in input) {
        return gated(input);
    }
    if ('alike' in input) {
        return compared(fields(input, ['alike'])['alike']);
    }
    if ('learned' in input) {
        return learning(input);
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
    const redactor = redactorOf(input['rules']);
    if ('left_out' in input) {
        return redactor.leftOut.map((name) => name ?? null);
    }
    if ('value' in input) {
        return valued(redactor, input['value']);
    }
    if ('nested' in input) {
        const given = nesting(input['nested']);
        const { value, report } = redacted(redactor, nest(given));
        return { nested: described(given, value), report };
    }
    if ('repeated' in input) {
        const { value, report } = redacted(redactor, repeat(input['repeated']));
        return { repeated: repeated(value), report };
    }
    if ('text' in input) {
        return texted(redactor, text(input['text']));
    }
    if ('taken' in input) {
        const given = text(input['taken']);
        const taken = redactor.taken(given).map((secret) => secret.expose());
        return { text: redactor.text(given), taken };
    }
    if ('scan' in input) {
        return redactor.scan(text(input['scan']));
    }
    if ('pieces' in input) {
        const longestLine = input['longest_line'] as number | undefined;
        const pieces = list(input['pieces']).map((piece) => bytes(text(piece)));
        const answer = streamed(redactor, pieces, longestLine);
        if (longestLine !== undefined) {
            // The longest line is a whole number of bytes, whatever follows its point.
            same(streamed(redactor, pieces, longestLine + 0.5), answer, 'half a byte counts');
        }
        return answer;
    }
    const lines = list(input['lines']).map(text);
    if (lines.length === 0) {
        throw new TypeError('there is nothing to redact');
    }
    return lines.filter((line) => redactor.text(line) !== line);
}

const made = new Map<string, Redactor>();

/** The redactor of `given`, made once: most vectors have the rules that ship. */
function redactorOf(given: unknown = {}): Redactor {
    const name = sorted(given);
    const redactor = made.get(name) ?? new Redactor(rules(fields(given)));
    made.set(name, redactor);
    return redactor;
}

/** A value too deep to write out, described: `value` within `levels` lists or objects. */
/** What `redactor` answers for `given`, which is the same where what it answers is given again. */
function redacted(redactor: Redactor, given: unknown): Answered {
    const report: Report = new Map();
    const value = redactor.value(given, report);
    const again: Report = new Map();
    same(redactor.value(value, again), value, 'twice is not once');
    same(again.size, 0, 'a second time reports something');
    return { value, report: reported(report) };
}

interface Answered {
    readonly value: unknown;
    readonly report: Record<string, number>;
}

function valued(redactor: Redactor, given: unknown): Answered {
    const before = JSON.stringify(given);
    const answer = redacted(redactor, given);
    same(JSON.stringify(given), before, 'what was given is changed');
    // A vector is JSON, and JavaScript holds the same value in more ways than JSON writes.
    for (const [spelled, how] of [
        [shared(given, new Map()), 'with its equal parts one object'],
        [asked(given), 'behind a toJSON'],
    ] as const) {
        const other: Report = new Map();
        const answered = { value: redactor.value(spelled, other), report: reported(other) };
        same(answered, answer, `it is answered otherwise ${how}`);
    }
    return answer;
}

/** `value` with every list and object that is written the same as an earlier one being that one. */
function shared(value: unknown, seen: Map<string, unknown>): unknown {
    if (typeof value !== 'object' || value === null) {
        return value;
    }
    const copy: unknown = Array.isArray(value)
        ? value.map((item) => shared(item, seen))
        : Object.fromEntries(
              Object.entries(value).map(([name, held]) => [name, shared(held, seen)]),
          );
    const written = JSON.stringify(copy);
    const first = seen.get(written) ?? copy;
    seen.set(written, first);
    return first;
}

/** `value` with each part of it what a `toJSON` answers. */
function asked(value: unknown): unknown {
    const inner: unknown =
        typeof value !== 'object' || value === null
            ? value
            : Array.isArray(value)
              ? value.map(asked)
              : Object.fromEntries(
                    Object.entries(value).map(([name, held]) => [name, asked(held)]),
                );
    return { toJSON: () => inner };
}

/**
 * `report` as an object, refused where its rules are not in the order of their names by their bytes
 * of UTF-8, which is the order the Rust crate's report has.
 */
function reported(report: Report): Record<string, number> {
    const names = Array.from(report.keys());
    const inOrder = names.toSorted((one, other) => {
        const [a, b] = [bytes(one), bytes(other)];
        const at = a.findIndex((byte, index) => byte !== b[index]);
        return at < 0 ? a.length - b.length : Number(a[at]) - (b[at] ?? -1);
    });
    same(names, inOrder, 'the rules of a report are not in the order of their names');
    return Object.fromEntries(report);
}

function texted(redactor: Redactor, given: string): unknown {
    const report: Report = new Map();
    const once = redactor.text(given, report);
    const again: Report = new Map();
    same(redactor.text(once, again), once, 'twice is not once');
    same(again.size, 0, 'a second time reports something');
    return { text: once, report: reported(report) };
}

/** Refuses a vector whose text is answered otherwise where it arrives in two pieces. */
export function cut(input: Fields, step = 1): void {
    const redactor = redactorOf(input['rules']);
    const given = text(input['text']);
    const answer = texted(redactor, given);
    const all = bytes(given);
    for (let at = 0; at <= all.length; at += step) {
        const pieces = streamed(redactor, [all.subarray(0, at), all.subarray(at)]);
        same(pieces, answer, `cut at ${at}`);
    }
}

function streamed(redactor: Redactor, pieces: readonly Uint8Array[], longestLine?: number) {
    const stream = redactor.stream({ longestLine });
    const out = [...pieces.map((piece) => stream.push(piece)), stream.finish()];
    return { text: together(out), report: reported(stream.report) };
}

function rules(given: Fields): Options {
    fields(given, [
        'marker',
        'named_known',
        'keys',
        'shapes',
        'known',
        'shortest_known',
        'references',
        'handed',
        'marker_key',
    ]);
    return {
        marker: optional(given['marker']),
        namedKnown: given['named_known'] === undefined ? undefined : given['named_known'] === true,
        keys: given['keys'] === undefined ? undefined : keys(fields(given['keys'])),
        shapes: given['shapes'] === undefined ? undefined : list(given['shapes']).map(shape),
        known: list(given['known']).map((known) => {
            const { value, name, replacement } = fields(known, ['value', 'name', 'replacement']);
            return {
                value: text(value),
                name: optional(name),
                replacement: optional(replacement),
            };
        }),
        shortestKnown: given['shortest_known'] as number | undefined,
        references:
            given['references'] === undefined ? undefined : keys(fields(given['references'])),
        handed: given['handed'] === undefined ? undefined : list(given['handed']).map(text),
        markerKey: optional(given['marker_key']),
    };
}

function shape(given: unknown): Shape {
    if (typeof given === 'object' && given !== null && 'after' in given) {
        const { name, after } = fields(given, ['name', 'after']);
        return segmentAfter(text(name), text(after));
    }
    const { name, pattern, proof, checksum } = fields(given, [
        'name',
        'pattern',
        'proof',
        'checksum',
    ]);
    return {
        name: text(name),
        pattern: text(pattern),
        proof: Array.isArray(proof) ? proof.map(text) : optional(proof),
        checksum: checksum === undefined ? undefined : named(checksum),
    };
}

/** The checksum `given` names, which has to be one there is. */
function named(given: unknown): Checksum {
    if (!(CHECKSUMS as readonly unknown[]).includes(given)) {
        throw new TypeError(`${text(given)} is no checksum`);
    }
    return given as Checksum;
}

function keys(given: Fields): Keys {
    fields(given, ['sets', 'named', 'holding', 'ending']);
    return {
        sets: list(given['sets']).map((set) => {
            if (!SETS.includes(set)) {
                throw new TypeError(`${text(set)} is no set of keys`);
            }
            return set as KeySet;
        }),
        named: list(given['named']).map(text),
        holding: list(given['holding']).map(text),
        ending: list(given['ending']).map(text),
    };
}

/** What a gate of the secrets `input` gives answers. */
function gated(input: Fields): unknown {
    fields(input, ['gate', 'rules', 'finds', 'checked', 'redacted']);
    const gate = new Gate(list(input['gate']).map((secret) => new Secret(text(secret))));
    if ('finds' in input) {
        return gate.finds(text(input['finds']));
    }
    const checked =
        'checked' in input
            ? gate.check(text(input['checked']))
            : gate.redacted(redactorOf(input['rules']), text(input['redacted']));
    same(
        JSON.stringify(checked),
        JSON.stringify(checked.text),
        'a checked text is written as another',
    );
    return { text: checked.text };
}

/** The first difference of two values, as `given` compares them. */
function compared(given: unknown): unknown {
    const { held, taken, fresh } = fields(given, ['held', 'taken', 'fresh']);
    let alike = new Alike();
    if (fresh !== undefined) {
        const { uuids, moments, hex } = fields(fresh, ['uuids', 'moments', 'hex']);
        alike = Alike.exact();
        alike = uuids === false ? alike : alike.uuids();
        alike = moments === false ? alike : alike.moments();
        for (const digits of hex === undefined ? [32] : list(hex)) {
            alike = alike.hex(digits as number);
        }
    }
    return { difference: alike.difference(held, taken)?.pointers ?? null };
}

function secretOf(given: unknown): Secret {
    const { value, name } = fields(given, ['value', 'name', 'expires']);
    return new Secret(text(value), optional(name));
}

/** The secret `given` names, carrying when it expires where it says. */
function carried(given: unknown): Secret {
    const { expires } = fields(given);
    const secret = secretOf(given);
    return expires === undefined ? secret : secret.withExpires(new Date(text(expires)));
}

/** That values cannot be held for the length of time a vector names, by the kind the bridge gives it. */
class Unheld extends Error {
    readonly kind = 'request';
}

/** The answer of each step to values learned as `input` says. */
function learning(input: Fields): unknown {
    fields(input, ['rules', 'learned', 'steps']);
    const given = fields(input['learned'], [
        'shortest',
        'timed',
        'margin',
        'retained',
        'many',
        'spelled',
    ]);
    const learned = new Learned(given['shortest'] as number, rules(fields(input['rules'] ?? {})));
    // A timed of system leaves the clock the values are made with.
    const clock =
        given['timed'] === undefined || given['timed'] === 'system'
            ? undefined
            : new StoppedClock(new Date(text(given['timed'])));
    if (clock !== undefined) {
        learned.timed(clock);
    } else if (given['timed'] === undefined) {
        learned.forGood();
    }
    if (given['many'] !== undefined) {
        learned.crowdedPast(given['many'] as number);
    }
    try {
        if (given['margin'] !== undefined) {
            learned.margin(given['margin'] as number);
        }
        if (given['retained'] !== undefined) {
            learned.retained(given['retained'] as number);
        }
    } catch (error) {
        throw error instanceof RangeError ? new Unheld() : error;
    }
    if (given['spelled'] === true) {
        learned.spelled();
    }
    return list(input['steps']).map((step) => {
        const [[what, held] = []] = Object.entries(fields(step));
        switch (what) {
            case 'keep':
                learned.keep(carried(held));
                return null;
            case 'keep_until':
                learned.keepUntil(secretOf(held), new Date(text(fields(held)['expires'])));
                return null;
            case 'sent':
                learned.sent(
                    list(held).reduce<SecretText>((sent, piece) => {
                        const { plain, secret } = fields(piece, ['plain', 'secret']);
                        return plain === undefined
                            ? sent.andSecret(carried(secret))
                            : sent.and(text(plain));
                    }, SecretText.empty()),
                );
                return null;
            case 'at':
                if (clock === undefined) {
                    throw new TypeError('a clock is set where there is none');
                }
                if (held === null) {
                    // Past the last time a timestamp holds, and read once.
                    clock.set(new Date(8_640_000_000_000_000));
                    return learned.crowded() ?? null;
                }
                clock.set(new Date(text(held)));
                return null;
            case 'crowded':
                return learned.crowded() ?? null;
            case 'many':
                return learned.many();
            case 'text':
                return texted(learned.redactor(), text(held));
            default:
                throw new TypeError(`${String(what)} is no step`);
        }
    });
}
