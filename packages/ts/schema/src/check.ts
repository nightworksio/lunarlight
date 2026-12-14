// A value held to a schema, and the first place it is off, as the Rust crate finds it.
//
// The keywords of a schema are applied in one order, the order of `KEYWORDS`, and the members and
// items of a value in the order they are written, so the place a value is first off is the same in
// every language. A keyword that applies schemas to parts of the value, or to the value itself,
// answers with the place found within them; one that counts how many of its schemas a value meets,
// `anyOf`, `oneOf`, `not` and `contains`, answers as itself.

import { type JsonError, parse } from '@nightworksio/lunarlight-json';

import type { Keywords, Schema } from './compile.ts';
import { SchemaError } from './error.ts';
import { held } from './found.ts';
import type { Decimal } from './number.ts';
import type { Regex } from './regex.ts';
import { equal, type Held, heldOf, type Said } from './value.ts';

/**
 * Where a value is off its schema: the keyword it does not meet, the keyword's place in the schema,
 * and the bytes of the value that do not meet it.
 *
 * It names the value by its bytes alone, so a value that holds a credential can be logged by where
 * it failed without the credential.
 */
export class Failure {
    /** The name of the document the keyword is in, as the caller gave it. */
    readonly document: string;
    /**
     * The JSON Pointer of the keyword in its document, or of the schema itself where it is
     * `false`.
     */
    readonly at: string;
    /** The keyword the value does not meet, or `false` for the schema that no value meets. */
    readonly keyword: string;
    /**
     * The bytes of the value checked that do not meet it: a member's value, an item, or, for
     * `propertyNames`, a key.
     */
    readonly span: readonly [number, number];

    /** @internal */
    constructor(document: string, at: string, keyword: string, span: readonly [number, number]) {
        this.document = document;
        this.at = at;
        this.keyword = keyword;
        this.span = span;
    }

    /** Where it is, and nothing of the value. */
    toString(): string {
        const [start, end] = this.span;
        return (
            `the value at bytes ${start}..${end} does not meet \`${this.keyword}\` at ` +
            `${JSON.stringify(this.at)} in ${JSON.stringify(this.document)}`
        );
    }
}

/** Where a value was found off, before its place is written out. */
interface Found {
    readonly id: number;
    readonly keyword: string;
    readonly span: readonly [number, number];
}

/** @internal `text` held to `schema`, as {@link Schema.check} says. */
export function checked(schema: Schema, text: string): Failure | undefined {
    let value: Held;
    try {
        value = heldOf(parse(text, schema.limits().json()).root());
    } catch (error) {
        // Reading a text throws nothing but why it is no JSON.
        throw new SchemaError('json', { offset: (error as JsonError).at });
    }
    const found = new Run(schema).apply(schema.entry, value, 1);
    if (found === undefined) {
        return undefined;
    }
    const [document, at] = schema.place(found.id);
    return new Failure(
        document,
        (found.keyword === 'false' ? at : at.child(found.keyword)).toString(),
        found.keyword,
        found.span,
    );
}

/** Off at the schema `id`, by `keyword`, at `value`. */
function off(id: number, keyword: string, value: Held): Found {
    return { id, keyword, span: value.span };
}

/** Whether `value` is of one of the types of `set`. */
function typed(set: number, value: Held): boolean {
    const said = value.said;
    switch (said.kind) {
        case 'null':
            return (set & 1) !== 0;
        case 'boolean':
            return (set & 2) !== 0;
        case 'object':
            return (set & 4) !== 0;
        case 'array':
            return (set & 8) !== 0;
        case 'number':
            return (set & 16) !== 0 || ((set & 64) !== 0 && said.number.isInteger());
        case 'string':
            return (set & 32) !== 0;
    }
}

/**
 * How many characters `text` has, each a code point, as JSON Schema counts a length: its code
 * units, less the second of each surrogate pair. `json` reads no half of one alone.
 */
function characters(text: string): number {
    let count = 0;
    for (let at = 0; at < text.length; at += 1) {
        const unit = text.charCodeAt(at);
        // The second half of a pair is the same character as the first.
        if (unit < 0xdc00 || unit > 0xdfff) {
            count += 1;
        }
    }
    return count;
}

/** One check, and the work it has done. */
class Run {
    readonly #schema: Schema;
    #work = 0;

    constructor(schema: Schema) {
        this.#schema = schema;
    }

    /** `cost` more work done, refused past the limit. */
    #spend(cost: number): void {
        this.#work += cost;
        if (this.#work > this.#schema.limits().mostWork()) {
            throw new SchemaError('too_much');
        }
    }

    /**
     * Whether `regex` is found in `text`, its cost spent first: its cost for each character and
     * one.
     */
    #search(regex: Regex, text: string): boolean {
        this.#spend((characters(text) + 1) * regex.cost());
        return regex.search(text);
    }

    /** Whether `one` and `other` are equal, each pair of values compared spent as work. */
    #equal(one: Held, other: Held): boolean {
        return equal(one, other, () => {
            this.#spend(1);
        });
    }

    /** The schema `id` applied to `value`, `depth` schemas deep. */
    apply(id: number, value: Held, depth: number): Found | undefined {
        this.#spend(1);
        if (depth > this.#schema.limits().mostNesting()) {
            throw new SchemaError('too_deep');
        }
        const keywords = this.#schema.compiled[id];
        if (keywords === false) {
            return off(id, 'false', value);
        }
        if (keywords === undefined || keywords === true) {
            return undefined;
        }
        const deeper = depth + 1;
        if (keywords.reference !== undefined) {
            const found = this.apply(keywords.reference, value, deeper);
            if (found !== undefined) {
                return found;
            }
        }
        const asserted = this.#asserted(id, keywords, value);
        if (asserted !== undefined) {
            return asserted;
        }
        return (
            this.#kindly(id, keywords, value, deeper) ?? this.#combined(id, keywords, value, deeper)
        );
    }

    /** The keywords of the kind of value `value` is: a number's, a string's, an array's, an object's. */
    #kindly(id: number, keywords: Keywords, value: Held, deeper: number): Found | undefined {
        const said = value.said;
        switch (said.kind) {
            case 'number':
                return numbered(id, keywords, said.number, value);
            case 'string':
                return this.#stringed(id, keywords, said.text, value);
            case 'array':
                return this.#listed(id, keywords, said.items, value, deeper);
            case 'object':
                return this.#membered(id, keywords, said, value, deeper);
            case 'null':
            case 'boolean':
                return undefined;
        }
    }

    /** `type`, `const` and `enum`. */
    #asserted(id: number, keywords: Keywords, value: Held): Found | undefined {
        if (keywords.types !== undefined && !typed(keywords.types, value)) {
            return off(id, 'type', value);
        }
        if (keywords.constant !== undefined && !this.#equal(keywords.constant, value)) {
            return off(id, 'const', value);
        }
        if (
            keywords.enumeration !== undefined &&
            !this.#enumerates(keywords.enumeration, keywords.strings, value)
        ) {
            return off(id, 'enum', value);
        }
        return undefined;
    }

    /**
     * Whether `value` is one of `values`, an `enum`'s, whose strings are `strings`. A string equals
     * no value but a string, so it is looked up among the strings at once, as one pair compared: a
     * value of many strings held to an `enum` of many is checked in time that does not grow with
     * how many it lists.
     */
    #enumerates(values: readonly Held[], strings: ReadonlySet<string>, value: Held): boolean {
        const { said } = value;
        if (said.kind === 'string') {
            this.#spend(1);
            return strings.has(said.text);
        }
        return values.some((one) => this.#equal(one, value));
    }

    /** The keywords of a string: its length in characters, and `pattern`. */
    #stringed(id: number, keywords: Keywords, text: string, value: Held): Found | undefined {
        const length = characters(text);
        if (keywords.maxLength !== undefined && length > keywords.maxLength) {
            return off(id, 'maxLength', value);
        }
        if (keywords.minLength !== undefined && length < keywords.minLength) {
            return off(id, 'minLength', value);
        }
        if (keywords.pattern !== undefined && !this.#search(keywords.pattern, text)) {
            return off(id, 'pattern', value);
        }
        return undefined;
    }

    /** The keywords of an array. */
    #listed(
        id: number,
        keywords: Keywords,
        items: readonly Held[],
        value: Held,
        deeper: number,
    ): Found | undefined {
        const length = items.length;
        if (keywords.maxItems !== undefined && length > keywords.maxItems) {
            return off(id, 'maxItems', value);
        }
        if (keywords.minItems !== undefined && length < keywords.minItems) {
            return off(id, 'minItems', value);
        }
        if (keywords.uniqueItems) {
            for (const [at, one] of items.entries()) {
                for (let later = at + 1; later < length; later += 1) {
                    if (this.#equal(one, held(items, later))) {
                        return off(id, 'uniqueItems', value);
                    }
                }
            }
        }
        for (const [at, schema] of keywords.prefixItems.entries()) {
            const item = items[at];
            if (item === undefined) {
                break;
            }
            const found = this.apply(schema, item, deeper);
            if (found !== undefined) {
                return found;
            }
        }
        if (keywords.items !== undefined) {
            for (const item of items.slice(keywords.prefixItems.length)) {
                const found = this.apply(keywords.items, item, deeper);
                if (found !== undefined) {
                    return found;
                }
            }
        }
        if (keywords.contains !== undefined) {
            let count = 0;
            for (const item of items) {
                if (this.apply(keywords.contains, item, deeper) === undefined) {
                    count += 1;
                }
            }
            if (count < (keywords.minContains ?? 1)) {
                const keyword = keywords.minContains === undefined ? 'contains' : 'minContains';
                return off(id, keyword, value);
            }
            if (keywords.maxContains !== undefined && count > keywords.maxContains) {
                return off(id, 'maxContains', value);
            }
        }
        return undefined;
    }

    /** The keywords of an object. */
    #membered(
        id: number,
        keywords: Keywords,
        { members, byKey }: Extract<Said, { kind: 'object' }>,
        value: Held,
        deeper: number,
    ): Found | undefined {
        const length = members.length;
        if (keywords.maxProperties !== undefined && length > keywords.maxProperties) {
            return off(id, 'maxProperties', value);
        }
        if (keywords.minProperties !== undefined && length < keywords.minProperties) {
            return off(id, 'minProperties', value);
        }
        // Each member looked up is one work spent.
        const lookUp = (name: string): Held | undefined => {
            this.#spend(1);
            return byKey.get(name);
        };
        const has = (name: string): boolean => lookUp(name) !== undefined;
        if (keywords.required.some((name) => !has(name))) {
            return off(id, 'required', value);
        }
        for (const [name, needs] of keywords.dependentRequired) {
            if (has(name) && needs.some((need) => !has(need))) {
                return off(id, 'dependentRequired', value);
            }
        }
        for (const [name, schema] of keywords.properties) {
            const member = lookUp(name);
            const found = member === undefined ? undefined : this.apply(schema, member, deeper);
            if (found !== undefined) {
                return found;
            }
        }
        for (const member of members) {
            for (const [pattern, schema] of keywords.patternProperties) {
                if (this.#search(pattern, member.key)) {
                    const found = this.apply(schema, member.value, deeper);
                    if (found !== undefined) {
                        return found;
                    }
                }
            }
        }
        if (keywords.additionalProperties !== undefined) {
            for (const member of members) {
                // Looked up among the names at once, and spent as a lookup.
                this.#spend(1);
                if (keywords.named.has(member.key)) {
                    continue;
                }
                const matched = keywords.patternProperties.some(([pattern]) =>
                    this.#search(pattern, member.key),
                );
                const found = matched
                    ? undefined
                    : this.apply(keywords.additionalProperties, member.value, deeper);
                if (found !== undefined) {
                    return found;
                }
            }
        }
        if (keywords.propertyNames !== undefined) {
            for (const member of members) {
                const key: Held = {
                    span: member.keySpan,
                    said: { kind: 'string', text: member.key },
                };
                const found = this.apply(keywords.propertyNames, key, deeper);
                if (found !== undefined) {
                    return found;
                }
            }
        }
        for (const [name, schema] of keywords.dependentSchemas) {
            const found = has(name) ? this.apply(schema, value, deeper) : undefined;
            if (found !== undefined) {
                return found;
            }
        }
        return undefined;
    }

    /** `allOf`, `anyOf`, `oneOf`, `not`, and `if` with `then` and `else`. */
    #combined(id: number, keywords: Keywords, value: Held, deeper: number): Found | undefined {
        for (const schema of keywords.allOf) {
            const found = this.apply(schema, value, deeper);
            if (found !== undefined) {
                return found;
            }
        }
        if (
            keywords.anyOf.length > 0 &&
            !keywords.anyOf.some((schema) => this.apply(schema, value, deeper) === undefined)
        ) {
            return off(id, 'anyOf', value);
        }
        if (keywords.oneOf.length > 0) {
            let met = 0;
            for (const schema of keywords.oneOf) {
                if (this.apply(schema, value, deeper) === undefined) {
                    met += 1;
                    if (met > 1) {
                        return off(id, 'oneOf', value);
                    }
                }
            }
            if (met === 0) {
                return off(id, 'oneOf', value);
            }
        }
        if (keywords.not !== undefined && this.apply(keywords.not, value, deeper) === undefined) {
            return off(id, 'not', value);
        }
        if (keywords.when !== undefined) {
            const branch =
                this.apply(keywords.when, value, deeper) === undefined
                    ? keywords.then
                    : keywords.otherwise;
            if (branch !== undefined) {
                return this.apply(branch, value, deeper);
            }
        }
        return undefined;
    }
}

/** The keywords of a number. */
function numbered(id: number, keywords: Keywords, number: Decimal, value: Held): Found | undefined {
    const { multipleOf, maximum, exclusiveMaximum, minimum, exclusiveMinimum } = keywords;
    if (multipleOf !== undefined && !number.isMultipleOf(multipleOf)) {
        return off(id, 'multipleOf', value);
    }
    if (maximum !== undefined && number.compare(maximum) > 0) {
        return off(id, 'maximum', value);
    }
    if (exclusiveMaximum !== undefined && number.compare(exclusiveMaximum) >= 0) {
        return off(id, 'exclusiveMaximum', value);
    }
    if (minimum !== undefined && number.compare(minimum) < 0) {
        return off(id, 'minimum', value);
    }
    if (exclusiveMinimum !== undefined && number.compare(exclusiveMinimum) <= 0) {
        return off(id, 'exclusiveMinimum', value);
    }
    return undefined;
}
