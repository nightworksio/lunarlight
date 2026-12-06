// The wasm module as this package's engine: what the package hands it, and how its answers are read.

import type { Engine, Options, Stream } from './engine.ts';
import { RuleError } from './error.ts';
import { type Held, held, restored } from './json.ts';
import { Own } from './own.ts';
import type { Report } from './report.ts';

/**
 * The version of this package. A module is used only where it carries the redactor at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/** What this package asks of the module. */
interface Module {
    readonly versions: () => string;
    readonly Redactor: new (rules: string) => Made;
}

/** A redactor of the module, whose answers are JSON. */
interface Made {
    text(text: string): string;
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

let module: Module | undefined;

/**
 * Makes every {@link Redactor} made from now on use the wasm module, where it carries the redactor at
 * this package's version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without
 * the redactor or of another version is refused, and the package's own code is used, which answers
 * the same. The last module given decides: one that is refused puts the package's own code back.
 */
export async function useWasm(given: unknown): Promise<boolean> {
    module = undefined;
    try {
        module = matching(await given);
    } catch {
        // A module that cannot be loaded or asked is one that is refused.
    }
    return module !== undefined;
}

function matching(given: unknown): Module | undefined {
    const candidate = given as Partial<Module> | null | undefined;
    if (typeof candidate?.versions !== 'function' || typeof candidate.Redactor !== 'function') {
        return undefined;
    }
    const versions = JSON.parse(candidate.versions()) as Record<string, unknown> | null;
    return versions?.['redact'] === VERSION ? (candidate as Module) : undefined;
}

/** The engine of a redactor made now, from `options`. */
export function engine(options: Options): Engine {
    return module === undefined ? new Own(options) : new Wasm(module, options);
}

/** A redactor of the module. */
class Wasm implements Engine {
    readonly #made: Made;
    readonly #marker: string;

    constructor(module: Module, options: Options) {
        this.#marker = options.marker ?? '[REDACTED]';
        const rules = JSON.stringify(written(options));
        this.#made = through(() => new module.Redactor(rules));
    }

    text(given: string, report: Report): string {
        const { text, report: fired } = read(this.#made.text(given));
        // Where nothing fired, nothing changed: what was given is answered, halves of characters and
        // all, which the module reads as UTF-8 and so as U+FFFD.
        return added(report, fired) ? text : given;
    }

    value(value: unknown, report: Report): unknown {
        const given: Held = held(value);
        const json = JSON.stringify(given.sent);
        const { value: out, report: fired } = read(through(() => this.#made.value(json)));
        added(report, fired);
        return restored(given, out, this.#marker, (name) => read(this.#made.text(name)).text);
    }

    stream(longestLine: number | undefined): Stream {
        return new Streamed(this.#made.stream(longestLine));
    }
}

/** A stream of the module, whose report is kept as the package's own stream keeps its. */
class Streamed implements Stream {
    readonly report: Report = new Map();
    readonly #running: Running;

    constructor(running: Running) {
        this.#running = running;
    }

    push(piece: Uint8Array): Uint8Array {
        const out = this.#running.push(piece);
        this.#told();
        return out;
    }

    finish(): Uint8Array {
        const out = this.#running.finish();
        this.#told();
        return out;
    }

    /** What the module's stream has removed so far, which is every count there is. */
    #told(): void {
        const fired = JSON.parse(this.#running.report()) as Record<string, number>;
        for (const [rule, times] of Object.entries(fired)) {
            this.report.set(rule, times);
        }
    }
}

/**
 * The rules as the module reads them: the fields this package reads and no others, so that what else
 * a caller's object holds is passed over here as it is by the package's own code.
 */
function written({ marker, keys, shapes, known }: Options): object {
    return {
        marker,
        keys: keys && {
            sets: keys.sets,
            named: keys.named,
            holding: keys.holding,
            ending: keys.ending,
        },
        shapes: shapes?.map(({ name, pattern, proof }) => ({ name, pattern, proof })),
        known: known?.map(({ value, name }) => ({ value, name })),
    };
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
 * What `call` answers, or what the package's own code throws for what the module threw: a
 * {@link RuleError} of the same kind, or a `TypeError` where what was handed over could not be read,
 * which is the caller's mistake.
 */
function through<T>(call: () => T): T {
    try {
        return call();
    } catch (error) {
        const thrown = error as { readonly kind?: unknown; readonly message?: unknown } | null;
        const kind = thrown?.kind;
        const said = String(thrown?.message);
        if (kind === 'marker' || kind === 'pattern' || kind === 'known') {
            throw new RuleError(kind, said);
        }
        throw kind === 'request' ? new TypeError(said) : error;
    }
}
