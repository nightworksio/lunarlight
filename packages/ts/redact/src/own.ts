import { lineAt, lossy, utf8 } from '@nightworksio/lunarlight-shared';
import { REDACTED } from '@nightworksio/lunarlight-secret';

import { MarkerKey } from './drawn.ts';
import { type Keys, isCount, listed, meansOtherwise } from './keys.ts';
import { handedValues, knownValues, longEnough, markerKeyOf } from './known.ts';
import { type Report, count } from './report.ts';
import { Rules } from './rules.ts';
import { Compiled, shapes } from './shape.ts';
import { Spared } from './spared.ts';
import {
    type Engine,
    MOST_DEPTH,
    MOST_VALUES,
    type Options,
    type Sighting,
    type Stream,
} from './engine.ts';
import { TooMany } from './error.ts';
import { Stream as OwnStream } from './stream.ts';

const SHIPPED: Keys = { sets: ['credentials', 'private_content'] };

/**
 * The package's own engine, which {@link Redactor} uses where it is given no module. It reads JSON,
 * as the module does: what JavaScript means beyond it is settled before either is asked.
 */
export class Own implements Engine {
    readonly marker: string;
    readonly #rules: Rules;

    /** @throws {@link RuleError} where the marker, its key or a pattern cannot be used. */
    constructor(options: Options) {
        this.marker = options.marker ?? REDACTED;
        const key = markerKeyOf(options.markerKey);
        this.#rules = new Rules(
            this.marker,
            longEnough(knownValues(options.known), options.shortestKnown).long,
            listed(options.keys ?? SHIPPED),
            (options.shapes ?? shapes).map((shape) => new Compiled(shape)),
            options.namedKnown ?? false,
            new Spared(
                options.references && listed(options.references),
                handedValues(options.handed),
            ),
            key === undefined ? undefined : new MarkerKey(key),
        );
    }

    text(given: string, report: Report): string {
        const redacted = this.#rules.redacted(utf8(given), 0, report);
        return redacted ? lossy(redacted) : given;
    }

    taken(given: string): string[] {
        const text = utf8(given);
        return this.#rules
            .taken(text)
            .map(({ given: [start, end] }) => lossy(text.subarray(start, end)));
    }

    scan(given: string): Sighting[] {
        const text = utf8(given);
        // The lines are counted on from the secret before, so each byte is looked at once.
        let [from, line] = [0, 1];
        return this.#rules.taken(text).map(({ given: [offset], order }) => {
            line += lineAt(text.subarray(from), offset - from) - 1;
            from = offset;
            return { rule: this.#rules.name(order), offset, line };
        });
    }

    value(value: unknown, report: Report): unknown {
        return this.#read(value, 0, report, { read: 1, texts: new Map() });
    }

    keyed(name: string): boolean {
        const rules = this.#rules;
        return (rules.key(name) ?? rules.key(this.text(name, new Map()))) !== undefined;
    }

    stream(longestLine: number | undefined): Stream {
        return new OwnStream(this.#rules, longestLine);
    }

    /**
     * `value`, which has `depth` lists and objects around it, redacted. Its depth is bounded by what
     * it is handed, which is read to {@link MOST_DEPTH} at the most, so it may call itself for each.
     */
    #read(value: unknown, depth: number, report: Report, reading: Reading): unknown {
        if (typeof value === 'string') {
            return this.#texted(value, report, reading);
        }
        if (typeof value !== 'object' || value === null) {
            return value;
        }
        if (depth >= MOST_DEPTH) {
            count(report, 'overlong');
            return this.marker;
        }
        return Array.isArray(value)
            ? value.map((item: unknown) => this.#read(item, depth + 1, report, another(reading)))
            : this.#fields(Object.entries(value), depth + 1, report, reading);
    }

    /**
     * The names of fields are text like any other: a map may be keyed by the very token it is about.
     * Where two of them come out the same, what is under them is removed too, since which was whose
     * cannot be said. What was under them is still read, so a report counts what was in it.
     */
    #fields(
        fields: readonly [string, unknown][],
        depth: number,
        report: Report,
        reading: Reading,
    ): unknown {
        const { marker } = this;
        const redacted = new Map<string, unknown>();
        for (const [name, value] of fields) {
            const shown = this.#texted(name, report, reading);
            const matched = this.#rules.key(name) === undefined ? shown : name;
            const rule = this.#rules.key(matched);
            // What is spared stays, and is read as text is. A setting's value goes whatever it
            // says, as the withholder takes it; a key of another set keeps a count or a result.
            const spared = typeof value === 'string' && this.#rules.spares(matched, value);
            const otherwise = !this.#rules.setting(matched) && isOtherwise(name, value);
            const left =
                rule === undefined || spared || otherwise
                    ? this.#read(value, depth, report, another(reading))
                    : this.#removed(value, rule, report);
            redacted.set(shown, redacted.has(shown) ? marker : left);
        }
        // Not by assigning each, which would make `__proto__` something else than a name.
        return Object.fromEntries(redacted);
    }

    /**
     * The marker that stands for `value`, which `rule` of a key removes, counted unless the value is a
     * marker already. One is drawn from a text alone.
     */
    #removed(value: unknown, rule: string, report: Report): string {
        const text = typeof value === 'string' ? value : undefined;
        if (text !== undefined && this.#rules.isMarker(text)) {
            return text;
        }
        count(report, rule);
        return text === undefined ? this.marker : this.#rules.markerOf(text);
    }

    /**
     * `text` redacted, and what fired in it, redacted once a value: the fields of a list of objects
     * are mostly named the same in each, and often hold the same texts.
     */
    #texted(text: string, report: Report, reading: Reading): string {
        let known = reading.texts.get(text);
        if (known === undefined) {
            const fired: Report = new Map();
            known = { shown: this.text(text, fired), fired };
            reading.texts.set(text, known);
        }
        for (const [rule, times] of known.fired) {
            report.set(rule, (report.get(rule) ?? 0) + times);
        }
        return known.shown;
    }
}

/** A text as {@link Own} redacts it, and what fired in it. */
interface Texted {
    readonly shown: string;
    readonly fired: Report;
}

/** How far a value has been read. */
interface Reading {
    /** How many values were read, the one being read included. */
    read: number;
    /** The texts redacted so far. */
    readonly texts: Map<string, Texted>;
}

/** `reading` with the next value that is read counted, which is refused where it is one too many. */
function another(reading: Reading): Reading {
    if (reading.read === MOST_VALUES) {
        throw new TooMany();
    }
    reading.read++;
    return reading;
}

/**
 * Whether `value` is no credential under `name`, which has another meaning: a count, or a result
 * or a path written as text. A list or an object is written with a bracket first, which no result
 * of a test and no path begins with.
 */
function isOtherwise(name: string, value: unknown): boolean {
    if (typeof value === 'number') {
        return isCount(name, value);
    }
    return (typeof value !== 'object' || value === null) && meansOtherwise(name, String(value));
}
