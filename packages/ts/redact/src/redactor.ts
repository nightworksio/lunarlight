import type { Engine, Options, Stream } from './engine.ts';
import type { Report } from './report.ts';
import { engine } from './wasm.ts';

/**
 * Removes credentials, by every rule it was made with at once. Nothing about it shows a known value.
 *
 * It is made with the engine that is in use when it is made: the wasm module where {@link useWasm}
 * was given one that matches this package, and the package's own code otherwise. The two answer the
 * same.
 */
export class Redactor {
    readonly #engine: Engine;

    /** @throws {@link RuleError} where the marker or a pattern cannot be used. */
    constructor(options: Options = {}) {
        this.#engine = engine(options);
    }

    /**
     * `text` without what the rules match. What fired is added to `report`.
     *
     * The keys are looked for as text writes them: `password=…`, `client_secret: "…"`, a query, a form,
     * and JSON, also within a string. Use {@link value} for a document that can be parsed. It knows
     * where a value ends, and this has to read it.
     */
    text(given: string, report: Report = new Map()): string {
        return this.#engine.text(given, report);
    }

    /**
     * `value`, which is JSON or becomes it, without whatever is under one of the keys, at any depth, and
     * what the rules over text match in every other string. What fired is added to `report`.
     *
     * What is under a key goes whole, a list or an object included: a client logs a header's value as a
     * list of one. A number or a boolean under any other key is left as it is.
     */
    value(value: unknown, report: Report = new Map()): unknown {
        return this.#engine.value(value, report);
    }

    /** A stream that answers as {@link text} does, for text that arrives in pieces. */
    stream(options: { readonly longestLine?: number | undefined } = {}): Stream {
        return this.#engine.stream(options.longestLine);
    }
}
