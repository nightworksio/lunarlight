import type { Engine, Options, Stream } from './engine.ts';
import { held, restored } from './json.ts';
import { type Report, inOrder } from './report.ts';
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
        const text = this.#engine.text(given, report);
        inOrder(report);
        return text;
    }

    /**
     * `value`, which is JSON or becomes it, without whatever is under one of the keys, at any depth, and
     * what the rules over text match in every other string. What fired is added to `report`.
     *
     * What is under a key goes whole, a list or an object included: a client logs a header's value as a
     * list of one. A number or a boolean under any other key is left as it is.
     *
     * A value is read as `JSON.stringify` would write it: a `toJSON` is asked, with the name it is
     * under, and what it answers is what is redacted and what a key's rule judges. Bytes, what leads
     * back to itself and what is more than a thousand deep become the marker. What JSON cannot write,
     * such as `undefined`, `NaN` or a `bigint`, stays what it is unless it is under a key. An object
     * that is reached twice is redacted, and counted, each time it is reached.
     */
    value(value: unknown, report: Report = new Map()): unknown {
        const engine = this.#engine;
        const given = held(value);
        const out = engine.value(given.sent, report);
        inOrder(report);
        // The name a field came out under is asked for apart, and what fires in it was counted above.
        return restored(given, out, engine.marker, (name) => engine.text(name, new Map()));
    }

    /**
     * A stream that answers as {@link text} does, for text that arrives in pieces.
     *
     * `longestLine` is the longest line it reads whole, in bytes: a whole number that fits in 32 bits,
     * and what is given is read as one, the way `>>> 0` reads it. So `8.9` is 8, and what is no
     * number is 0, with which every line that is not empty is too long.
     */
    stream(options: { readonly longestLine?: number | null | undefined } = {}): Stream {
        const longest = options.longestLine ?? undefined;
        return this.#engine.stream(longest === undefined ? undefined : longest >>> 0);
    }
}
