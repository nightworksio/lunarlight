import { text, utf8 } from './bytes.ts';
import { type Keys, isCount, listed, meansOtherwise } from './keys.ts';
import { type Report, count } from './report.ts';
import { type Known, Rules } from './rules.ts';
import { type Shape, Compiled, shapes } from './shape.ts';
import { Stream } from './stream.ts';

/**
 * What a {@link Redactor} is made of. What is left out is what ships: forgetting to ask for a rule must
 * not be how a token is logged.
 */
export interface Options {
    /**
     * What is written in place of what is removed, `[REDACTED]` unless it is given. One spelling,
     * because a reader searches a log for it to check that the log was scrubbed.
     */
    readonly marker?: string | undefined;
    /**
     * The keys whose value is removed, and no others. The sets `credentials` and `private_content`,
     * unless it is given.
     */
    readonly keys?: Keys | undefined;
    /** The shapes that are removed, and no others. {@link shapes}, unless it is given. */
    readonly shapes?: readonly Shape[] | undefined;
    /**
     * The exact values that are removed, wherever they are written.
     *
     * Hand over credentials and nothing beside them. An account's provider or its address is not a
     * secret, and looking for it takes an ordinary word out of every line. A blank value is left out.
     */
    readonly known?: readonly Known[] | undefined;
}

const SHIPPED: Keys = { sets: ['credentials', 'private_content'] };

/** The deepest a value is read. What is further down goes, since nobody can say what is in it. */
const DEEPEST = 1_000;

/**
 * Removes credentials, by every rule it was made with at once. Nothing about it shows a known value.
 */
export class Redactor {
    readonly #rules: Rules;

    /** @throws {@link RuleError} where the marker or a pattern cannot be used. */
    constructor(options: Options = {}) {
        this.#rules = new Rules(
            options.marker ?? '[REDACTED]',
            options.known ?? [],
            listed(options.keys ?? SHIPPED),
            (options.shapes ?? shapes).map((shape) => new Compiled(shape)),
        );
    }

    /**
     * `text` without what the rules match. What fired is added to `report`.
     *
     * The keys are looked for as text writes them: `password=…`, `client_secret: "…"`, a query, a form,
     * and JSON, also within a string. Use {@link value} for a document that can be parsed. It knows
     * where a value ends, and this has to read it.
     */
    text(given: string, report: Report = new Map()): string {
        const redacted = this.#rules.redacted(utf8(given), 0, report);
        return redacted ? text(redacted) : given;
    }

    /**
     * `value`, which is JSON or becomes it, without whatever is under one of the keys, at any depth, and
     * what the rules over text match in every other string. What fired is added to `report`.
     *
     * What is under a key goes whole, a list or an object included: a client logs a header's value as a
     * list of one. A number or a boolean under any other key is left as it is.
     */
    value(value: unknown, report: Report = new Map()): unknown {
        return this.#value(value, report, new Map(), 0, '');
    }

    /** A stream that answers as {@link text} does, for text that arrives in pieces. */
    stream(options: { readonly longestLine?: number | undefined } = {}): Stream {
        return new Stream(this.#rules, options.longestLine);
    }

    /** `value`, which is under `key` as `JSON.stringify` names it: `toJSON` is told which. */
    #value(
        value: unknown,
        report: Report,
        read: Map<object, unknown>,
        depth: number,
        key: string,
    ): unknown {
        if (typeof value === 'string') {
            return this.text(value, report);
        }
        if (typeof value !== 'object' || value === null) {
            return value;
        }
        // Bytes are no text to read, and what is further down or leads back here has no end.
        if (ArrayBuffer.isView(value) || depth > DEEPEST) {
            return this.#rules.marker;
        }
        if (!read.has(value)) {
            read.set(value, this.#rules.marker);
            const held = this.#held(value, report, read, depth + 1, key);
            read.set(value, held);
        }
        return read.get(value);
    }

    #held(
        value: object,
        report: Report,
        read: Map<object, unknown>,
        depth: number,
        key: string,
    ): unknown {
        if ('toJSON' in value && typeof value.toJSON === 'function') {
            const json: unknown = Reflect.apply(value.toJSON, value, [key]);
            return this.#value(json, report, read, depth, key);
        }
        return Array.isArray(value)
            ? value.map((item, index) => this.#value(item, report, read, depth, String(index)))
            : this.#fields(Object.entries(value), report, read, depth);
    }

    /**
     * The names of fields are text like any other: a map may be keyed by the very token it is about.
     * Where two of them come out the same, what is under them is removed too, since which was whose
     * cannot be said.
     */
    #fields(
        fields: readonly [string, unknown][],
        report: Report,
        read: Map<object, unknown>,
        depth: number,
    ): unknown {
        const { marker } = this.#rules;
        const redacted = new Map<string, unknown>();
        for (const [name, value] of fields) {
            const shown = this.text(name, report);
            const rule = this.#rules.key(name) ?? this.#rules.key(shown);
            let left: unknown = marker;
            const otherwise =
                typeof value === 'number'
                    ? isCount(name, value)
                    : meansOtherwise(name, written(value));
            if (rule === undefined || otherwise) {
                left = this.#value(value, report, read, depth, name);
            } else if (value !== marker) {
                count(report, rule);
            }
            redacted.set(shown, redacted.has(shown) ? marker : left);
        }
        // Not by assigning each, which would make `__proto__` something else than a name.
        return Object.fromEntries(redacted);
    }
}

/** `value` as text, where it is no list or object, and a string without its quotes. */
function written(value: unknown): string {
    // Stryker disable next-line StringLiteral: no list or object is a result or a path, whatever it is written as.
    return typeof value === 'object' && value !== null ? '' : String(value);
}
