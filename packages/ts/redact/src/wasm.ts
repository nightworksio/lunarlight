// The wasm module as this package's engine: what the package hands it, and how its answers are read.

import {
    type Exports,
    type RequireWasm,
    type UseWasm,
    type WhyNot,
    handoff,
    through as handed,
} from '@nightworksio/lunarlight-handoff';
import { REDACTED } from '@nightworksio/lunarlight-secret';
import { isWellFormed } from '@nightworksio/lunarlight-shared';

import type { Engine, Options, Sighting, Stream } from './engine.ts';
import { RuleError, TooMany } from './error.ts';
import type { Keys } from './keys.ts';
import { handedValues, knownValues, longEnough, markerKeyOf } from './known.ts';
import type { Finds } from './layers.ts';
import { Own } from './own.ts';
import { type Report, inOrder } from './report.ts';

/**
 * The version of this package. A module is used only where it carries redact at this version, since
 * one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/**
 * What this package asks of the module. A value the rules know, and one a gate looks for, is handed
 * beside the rules, which name it by its place there, with its name at the same place in `names`:
 * the module holds it as a secret from there, and no secret is written into JSON.
 */
interface Module extends Exports {
    readonly Redactor: new (rules: string, values: string[], names: Named) => Made;
    readonly Gate: new (values: string[]) => Finds;
    readonly Alike: new (uuids: boolean, hex: Uint32Array, moments: boolean) => Compares;
    readonly spelled: (spelling: string, value: string, name: string | undefined) => string;
    readonly spellings: (value: string, name: string | undefined, eitherCase: boolean) => string[];
    readonly holdsKey: (keys: string, name: string) => boolean;
    readonly isReference: (name: Uint8Array) => boolean;
}

/** The name of each value handed beside the rules, at its place, where it has one. */
type Named = (string | undefined)[];

/** What the module compares two values with, which are JSON and answer JSON. */
export interface Compares {
    difference(held: string, taken: string): string;
}

/**
 * A redactor of the module, whose answers are JSON, but for what it takes out of a text: each is a
 * credential, handed as a text of its own, never inside JSON.
 */
interface Made {
    text(text: string): string;
    taken(text: string): string[];
    scan(text: string): string;
    value(value: string): string;
    stream(longestLine?: number): Running;
}

/** A stream of the module, whose report is JSON. */
interface Running {
    push(piece: Uint8Array): Uint8Array;
    finish(): Uint8Array;
    report(): string;
}

/** What the module answers for a text or a value: the result, and which rules fired how often. */
interface Answer {
    readonly text: string;
    readonly value: unknown;
    readonly report: Record<string, number>;
}

const taken = handoff<Module>('redact', VERSION, [
    'Redactor',
    'Gate',
    'Alike',
    'spelled',
    'spellings',
    'holdsKey',
    'isReference',
]);

/**
 * Makes every {@link Redactor}, gate and {@link Alike} made from now on, and every spelling and
 * reference asked for, use the wasm module, where it carries redact at this package's version, and
 * answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without
 * the redactor, of another version or broken off is refused, and the package's own code is used,
 * which answers the same: {@link whyNot} says which of those it was. The call made last decides,
 * whichever settles first, and one that is refused puts the package's own code back. With
 * `required`, it is {@link requireWasm}.
 */
export const useWasm: UseWasm = taken.useWasm;

/**
 * Takes a module as {@link useWasm} does, and from now on requires one: where it is refused, this
 * rejects with a `ModuleRequired`, and so does every later call that finds none in use, so that the
 * package's own code never answers in the module's place, for as long as the package is loaded.
 *
 * What the module cannot be handed, a text to spell that holds half of a character or a value to
 * compare that is no JSON, is then a `TypeError`.
 */
export const requireWasm: RequireWasm = taken.requireWasm;

/** Why no module answers, in words for a log, or nothing where one does. */
export const whyNot: WhyNot = taken.whyNot;

/**
 * Whether the module is asked for what it can be handed where `can` says so. What it cannot, the
 * package's own code answers, and nothing does where a module is required.
 *
 * @throws TypeError, which says that a module reads `what` alone, where one is required.
 */
export function handable(can: boolean, what: string): boolean {
    if (!can && taken.required()) {
        throw new TypeError(`a module that is required reads ${what} alone`);
    }
    return can;
}

/** Whether the module can be handed `value` to spell: it reads half of a character as U+FFFD. */
function spellable(value: string): boolean {
    return handable(isWellFormed(value), 'whole characters');
}

/** The engine of a redactor made now, from `options`. */
export function engine(options: Options): Engine {
    const module = taken.module();
    return module === undefined ? new Own(options) : new Wasm(module, options);
}

/** The module's gate for `values`, where a module is in use. */
export function gateOf(values: readonly string[]): Finds | undefined {
    const module = taken.module();
    if (module === undefined) {
        return undefined;
    }
    const gate = through(module, () => new module.Gate([...values]));
    return { finds: (text) => through(module, () => gate.finds(text)) };
}

/**
 * The module's comparison by shape, where a module is in use. A number of digits that is no length
 * of a text is left out: it is a shape nothing takes.
 */
export function alikeOf(
    uuids: boolean,
    hex: Iterable<number>,
    moments: boolean,
): Compares | undefined {
    const module = taken.module();
    if (module === undefined) {
        return undefined;
    }
    const lengths = [...hex].filter(
        (digits) => Number.isInteger(digits) && digits >= 1 && digits < 2 ** 32,
    );
    const alike = through(
        module,
        () => new module.Alike(uuids, Uint32Array.from(lengths), moments),
    );
    return { difference: (held, again) => through(module, () => alike.difference(held, again)) };
}

/**
 * `value` as the module writes it in `spelling`, where a module is in use and can be handed it. The
 * module holds the value as a secret while it spells it, and hands the spelling back as a text of
 * its own.
 */
export function spelledBy(value: string, spelling: string): string | undefined {
    const module = taken.module();
    return module === undefined || !spellable(value)
        ? undefined
        : through(module, () => module.spelled(spelling, value, undefined));
}

/**
 * Every spelling the module writes of `value`, a secret under `name` where it has one, where a
 * module is in use and can be handed it: each handed back as a text of its own, never inside JSON.
 */
export function spellingsBy(
    value: string,
    name: string | undefined,
    eitherCase: boolean,
): string[] | undefined {
    const module = taken.module();
    return module === undefined || !spellable(value)
        ? undefined
        : through(module, () => module.spellings(value, name, eitherCase));
}

/** Whether the module holds one of `keys` to be `name`, where one is in use. */
export function holdsKeyBy(keys: Keys, name: string): boolean | undefined {
    const module = taken.module();
    return module === undefined
        ? undefined
        : through(module, () => module.holdsKey(JSON.stringify(writtenKeys(keys)), name));
}

/** Whether the module holds `name`, a text's UTF-8, to be the name of a secret, where one is in use. */
export function isReferenceBy(name: Uint8Array): boolean | undefined {
    const module = taken.module();
    return module === undefined ? undefined : through(module, () => module.isReference(name));
}

/** A redactor of the module. */
class Wasm implements Engine {
    readonly marker: string;
    readonly #module: Module;
    readonly #made: Made;

    constructor(module: Module, options: Options) {
        this.marker = options.marker ?? REDACTED;
        const values: string[] = [];
        const names: Named = [];
        const rules = JSON.stringify(written(options, values, names));
        this.#module = module;
        this.#made = through(module, () => new module.Redactor(rules, values, names));
    }

    /** What `call` asks of the module's redactor. */
    #ask<T>(call: (made: Made) => T): T {
        return through(this.#module, () => call(this.#made));
    }

    text(given: string, report: Report): string {
        const { text, report: fired } = read(this.#ask((made) => made.text(given)));
        // Where nothing fired, nothing changed: what was given is answered, halves of characters and
        // all, which the module reads as UTF-8 and so as U+FFFD.
        return added(report, fired) ? text : given;
    }

    taken(given: string): string[] {
        return this.#ask((made) => made.taken(given));
    }

    scan(given: string): Sighting[] {
        return JSON.parse(this.#ask((made) => made.scan(given))) as Sighting[];
    }

    value(value: unknown, report: Report): unknown {
        const json = JSON.stringify(value);
        const { value: out, report: fired } = read(this.#ask((made) => made.value(json)));
        added(report, fired);
        return out;
    }

    keyed(name: string): boolean {
        // The module answers a value and not this, so it is asked for one: what is under the name
        // comes back as the marker, a text, only where a key's rule removed it.
        const json = JSON.stringify({ [name]: {} });
        const { value } = read(this.#ask((made) => made.value(json)));
        return typeof Object.values(value as object)[0] === 'string';
    }

    stream(longestLine: number | undefined): Stream {
        return new Streamed(
            this.#module,
            this.#ask((made) => made.stream(longestLine)),
        );
    }
}

/** A stream of the module, whose report is kept as the package's own stream keeps its. */
class Streamed implements Stream {
    readonly report: Report = new Map();
    readonly #module: Module;
    readonly #running: Running;

    constructor(module: Module, running: Running) {
        this.#module = module;
        this.#running = running;
    }

    push(piece: Uint8Array): Uint8Array {
        return this.#told((running) => running.push(piece));
    }

    finish(): Uint8Array {
        return this.#told((running) => running.finish());
    }

    /**
     * What `call` asks of the module's stream, and its report after: what it has removed so far,
     * which is every count there is.
     */
    #told(call: (running: Running) => Uint8Array): Uint8Array {
        const out = through(this.#module, () => call(this.#running));
        const fired = JSON.parse(through(this.#module, () => this.#running.report())) as Record<
            string,
            number
        >;
        for (const [rule, times] of Object.entries(fired)) {
            this.report.set(rule, times);
        }
        inOrder(this.report);
        return out;
    }
}

/**
 * The rules as the module reads them: the fields this package reads and no others, so that what else
 * a caller's object holds is passed over here as it is by the package's own code. Each value they
 * know is added to `values`, with its name at the same place in `names`, and named by its place.
 */
function written(
    {
        marker,
        namedKnown,
        keys,
        shapes,
        known,
        shortestKnown,
        references,
        handed,
        markerKey,
    }: Options,
    values: string[],
    names: Named,
): object {
    const key = markerKeyOf(markerKey);
    const lent = (value: string, name?: string): number => {
        names.push(name);
        return values.push(value) - 1;
    };
    // What is too short is left out here, where the redactor tells of it.
    const { long } = longEnough(knownValues(known), shortestKnown);
    const plain = long.filter(({ replacement }) => replacement === undefined);
    const replaced = long.filter(({ replacement }) => replacement !== undefined);
    return {
        marker,
        named_known: namedKnown,
        keys: keys && writtenKeys(keys),
        references: references && writtenKeys(references),
        shapes: shapes?.map(({ name, pattern, proof, checksum }) => ({
            name,
            pattern,
            proof,
            checksum,
        })),
        known: known === undefined ? undefined : plain.map(({ value, name }) => lent(value, name)),
        replaced:
            replaced.length === 0
                ? undefined
                : replaced.map(({ value, name, replacement }) => ({
                      text: replacement,
                      known: [lent(value, name)],
                  })),
        handed: handed === undefined ? undefined : handedValues(handed).map((value) => lent(value)),
        marker_key: key === undefined ? undefined : lent(key),
    };
}

/** Keys as the module reads them: the fields this package reads and no others. */
function writtenKeys({ sets, named, holding, ending }: Keys): object {
    return { sets, named, holding, ending };
}

function read(json: string): Answer {
    return JSON.parse(json) as Answer;
}

/** Adds what `fired` counts to `report`, and answers whether anything fired. */
function added(report: Report, fired: Record<string, number>): boolean {
    const rules = Object.entries(fired);
    for (const [rule, times] of rules) {
        report.set(rule, (report.get(rule) ?? 0) + times);
    }
    return rules.length > 0;
}

/**
 * What `call` asks of `module`, or what the package's own code throws for what the module threw: a
 * {@link RuleError} or {@link TooMany} of the same kind, or a `TypeError` where what was handed over could not be read,
 * which is the caller's mistake.
 */
function through<T>(module: Module, call: () => T): T {
    return handed(module, call, (kind, said) => {
        switch (kind) {
            case 'marker':
            case 'pattern':
            case 'known':
            case 'replacement':
            case 'marker_key':
                return new RuleError(kind, said);
            case 'too_many':
                return new TooMany();
            default:
                return undefined;
        }
    });
}
