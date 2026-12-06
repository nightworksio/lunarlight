import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';

import { type Keys, isCount, listed, meansOtherwise } from './keys.ts';
import { type Report, count } from './report.ts';
import { Rules } from './rules.ts';
import { Compiled, shapes } from './shape.ts';
import { DEEPEST, type Engine, type Options, type Stream } from './engine.ts';
import { Stream as OwnStream } from './stream.ts';

const SHIPPED: Keys = { sets: ['credentials', 'private_content'] };

/** The package's own engine, which {@link Redactor} uses where it is given no module. */
export class Own implements Engine {
    readonly #rules: Rules;

    /** @throws {@link RuleError} where the marker or a pattern cannot be used. */
    constructor(options: Options) {
        this.#rules = new Rules(
            options.marker ?? '[REDACTED]',
            options.known ?? [],
            listed(options.keys ?? SHIPPED),
            (options.shapes ?? shapes).map((shape) => new Compiled(shape)),
        );
    }

    text(given: string, report: Report): string {
        const redacted = this.#rules.redacted(utf8(given), 0, report);
        return redacted ? lossy(redacted) : given;
    }

    value(value: unknown, report: Report): unknown {
        return this.#value(value, report, new Map(), 0, '');
    }

    stream(longestLine: number | undefined): Stream {
        return new OwnStream(this.#rules, longestLine);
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
