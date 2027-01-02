// A module of the package's own making, which answers as the wasm module does, through the same
// interface, with the package's own engine behind it. The suite tests what the package hands a
// module with it, where no build of the module is.
import { wellFormed } from '@nightworksio/lunarlight-shared';

import { isBlank } from '../src/bytes.ts';
import { Comparison } from '../src/comparison.ts';
import type { Options, Spelling } from '../src/index.ts';
import { type Keys, listed, position } from '../src/keys.ts';
import { Layers } from '../src/layers.ts';
import { Own } from '../src/own.ts';
import { isReferenceName } from '../src/referenced.ts';
import type { Report } from '../src/report.ts';
import { texts, written } from '../src/spelled.ts';
import { VERSION } from '../src/wasm.ts';

/** An error as the module throws it: an `Error` with a `kind`. */
function failed(kind: string, message: string): Error {
    return Object.assign(new Error(message), { kind });
}

function answered(key: 'text' | 'value', result: unknown, report: Report): string {
    return JSON.stringify({ [key]: result, report: Object.fromEntries(report) });
}

class Redactor {
    readonly #own: Own;

    /** The rules, each value they know at the place they name in `values`, named as `names` say. */
    constructor(rules: string, values: string[] = [], names: (string | undefined)[] = []) {
        const written = JSON.parse(rules) as Omit<
            Options,
            'known' | 'namedKnown' | 'handed' | 'markerKey'
        > & {
            known?: number[];
            replaced?: { text: string; known: number[] }[];
            named_known?: boolean;
            handed?: number[];
            marker_key?: number;
        };
        const options: Options = {
            ...written,
            namedKnown: written.named_known,
            known: [
                ...(written.known ?? []).map((place): [number, undefined] => [place, undefined]),
                ...(written.replaced ?? []).flatMap(({ text, known }) =>
                    known.map((place): [number, string] => [place, text]),
                ),
            ].map(([place, replacement]) => ({
                value: values[place] ?? '',
                name: names[place],
                replacement,
            })),
            handed: written.handed?.map((place) => values[place] ?? ''),
            markerKey: written.marker_key === undefined ? undefined : values[written.marker_key],
        };
        if (options.marker !== undefined && typeof options.marker !== 'string') {
            throw failed('request', 'the request cannot be read, at line 1 column 12');
        }
        try {
            this.#own = new Own(options);
        } catch (error) {
            const { kind, message } = error as { kind: string; message: string };
            throw failed(kind, message);
        }
    }

    /** The text, which reaches the module as UTF-8, and so with each half of a character U+FFFD. */
    text(text: string): string {
        const report: Report = new Map();
        return answered('text', this.#own.text(wellFormed(text), report), report);
    }

    taken(text: string): string[] {
        return this.#own.taken(text);
    }

    scan(text: string): string {
        return JSON.stringify(this.#own.scan(text));
    }

    value(value: string): string {
        const report: Report = new Map();
        return answered('value', this.#own.value(JSON.parse(value), report), report);
    }

    stream(longestLine?: number): {
        push(piece: Uint8Array): Uint8Array;
        finish(): Uint8Array;
        report(): string;
    } {
        const stream = this.#own.stream(longestLine);
        return {
            push: (piece: Uint8Array): Uint8Array => stream.push(piece),
            finish: (): Uint8Array => stream.finish(),
            report: (): string => JSON.stringify(Object.fromEntries(stream.report)),
        };
    }
}

/** A gate, which is handed the secrets as a list and reads a text as its bytes. */
class Gate {
    readonly #own: Layers;

    constructor(values: string[]) {
        this.#own = new Layers(values.filter((value) => !isBlank(value)));
    }

    finds(text: Uint8Array): boolean {
        return this.#own.finds(text);
    }
}

/** A comparison by shape, of values written as JSON, answering JSON. */
class Alike {
    readonly #own: Comparison;

    constructor(uuids: boolean, hex: Uint32Array, moments: boolean) {
        this.#own = new Comparison(uuids, new Set(hex), moments);
    }

    difference(held: string, taken: string): string {
        return JSON.stringify(this.#own.first(JSON.parse(held), JSON.parse(taken)) ?? null);
    }
}

function spelled(spelling: string, value: string): string {
    try {
        return written(value, spelling as Spelling);
    } catch (error) {
        throw failed('request', (error as Error).message);
    }
}

// The name a module is handed beside a value is the name of what it answers, which a text does not
// carry: the package gives each spelling the secret's own name.
function spellings(value: string, _name: string | undefined, eitherCase: boolean): string[] {
    return isBlank(value) ? [] : texts(value, eitherCase);
}

function holdsKey(keys: string, name: string): boolean {
    return position(listed(JSON.parse(keys) as Keys), name) >= 0;
}

/** What the module exports of redact. */
interface Fake {
    readonly [name: string]: unknown;
    versions: () => string;
    Redactor: typeof Redactor;
    Gate: typeof Gate;
    Alike: typeof Alike;
    spelled: typeof spelled;
    spellings: typeof spellings;
    holdsKey: typeof holdsKey;
    isReference: typeof isReferenceName;
}

/** The module, carrying redact at `version`. */
export function fake(version: string = VERSION): Fake {
    return {
        versions: () => JSON.stringify({ redact: version }),
        Redactor,
        Gate,
        Alike,
        spelled,
        spellings,
        holdsKey,
        isReference: isReferenceName,
    };
}

export { failed };
