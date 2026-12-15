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
import { equal, type Held, heldOf, type Member, type Said } from './value.ts';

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

/** A schema, and the value or part of a value it is applied to. */
type Applied = readonly [number, Held];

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
    // The second half of a pair is the same character as the first.
    return text.length - (text.match(/[\uDC00-\uDFFF]/g)?.length ?? 0);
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
            this.#kindly(id, keywords, value, deeper) ??
            this.#combined(id, keywords, value, deeper) ??
            this.#formatted(id, keywords, value)
        );
    }

    /**
     * `format`, where the schema asserts it: a string not of the format it names, where that is one
     * of the formats asserted. It is applied last, as it comes last of the keywords, and each
     * character of the string is a work, as each is read once.
     */
    #formatted(id: number, keywords: Keywords, value: Held): Found | undefined {
        const formats = this.#schema.formats;
        const said = value.said;
        if (formats === undefined || keywords.format === undefined || said.kind !== 'string') {
            return undefined;
        }
        this.#spend(characters(said.text) + 1);
        const pattern = this.#schema.limits().mostPattern();
        return formats(keywords.format, said.text, pattern) === false
            ? off(id, 'format', value)
            : undefined;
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

    /**
     * The first place found off where each schema of `applied` is applied to the value it is paired
     * with, in the order they come: a keyword that applies schemas to parts of the value answers
     * with the place found within them.
     */
    #firstOff(deeper: number, ...applied: Iterable<Applied>[]): Found | undefined {
        for (const pairs of applied) {
            for (const [schema, part] of pairs) {
                const found = this.apply(schema, part, deeper);
                if (found !== undefined) {
                    return found;
                }
            }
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
        return (
            this.#counted(id, keywords, items, value) ??
            this.#firstOff(deeper, itemsApplied(keywords, items)) ??
            this.#contained(id, keywords, items, value, deeper)
        );
    }

    /** How many items an array has, and whether any is there twice. */
    #counted(
        id: number,
        keywords: Keywords,
        items: readonly Held[],
        value: Held,
    ): Found | undefined {
        if (keywords.maxItems !== undefined && items.length > keywords.maxItems) {
            return off(id, 'maxItems', value);
        }
        if (keywords.minItems !== undefined && items.length < keywords.minItems) {
            return off(id, 'minItems', value);
        }
        if (keywords.uniqueItems && this.#repeats(items)) {
            return off(id, 'uniqueItems', value);
        }
        return undefined;
    }

    /** Whether an item of `items` equals one after it, each pair compared spent as work. */
    #repeats(items: readonly Held[]): boolean {
        for (const [at, one] of items.entries()) {
            for (let later = at + 1; later < items.length; later += 1) {
                if (this.#equal(one, held(items, later))) {
                    return true;
                }
            }
        }
        return false;
    }

    /** `contains`, with how many items it asks to meet it at least and at most. */
    #contained(
        id: number,
        keywords: Keywords,
        items: readonly Held[],
        value: Held,
        deeper: number,
    ): Found | undefined {
        const { contains, minContains, maxContains } = keywords;
        if (contains === undefined) {
            return undefined;
        }
        const count = items.filter(
            (item) => this.apply(contains, item, deeper) === undefined,
        ).length;
        if (count < (minContains ?? 1)) {
            return off(id, minContains === undefined ? 'contains' : 'minContains', value);
        }
        if (maxContains !== undefined && count > maxContains) {
            return off(id, 'maxContains', value);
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
        return (
            this.#present(id, keywords, has, value) ??
            this.#firstOff(
                deeper,
                propertiesApplied(keywords, lookUp),
                this.#patternsApplied(keywords, members),
                this.#additionalApplied(keywords, members),
                namesApplied(keywords, members),
                dependentApplied(keywords, has, value),
            )
        );
    }

    /** `required` and `dependentRequired`: the members an object has to have. */
    #present(
        id: number,
        keywords: Keywords,
        has: (name: string) => boolean,
        value: Held,
    ): Found | undefined {
        if (keywords.required.some((name) => !has(name))) {
            return off(id, 'required', value);
        }
        const lacking = keywords.dependentRequired.some(
            ([name, needs]) => has(name) && needs.some((need) => !has(need)),
        );
        return lacking ? off(id, 'dependentRequired', value) : undefined;
    }

    /** `patternProperties`: each member's value, held to the schema of each pattern its key meets. */
    *#patternsApplied(keywords: Keywords, members: readonly Member[]): Generator<Applied> {
        for (const member of members) {
            for (const [pattern, schema] of keywords.patternProperties) {
                if (this.#search(pattern, member.key)) {
                    yield [schema, member.value];
                }
            }
        }
    }

    /**
     * `additionalProperties`: the value of each member that neither `properties` names nor a
     * pattern of `patternProperties` meets.
     */
    *#additionalApplied(keywords: Keywords, members: readonly Member[]): Generator<Applied> {
        const additional = keywords.additionalProperties;
        if (additional === undefined) {
            return;
        }
        for (const member of members) {
            // Looked up among the names at once, and spent as a lookup.
            this.#spend(1);
            if (
                !keywords.named.has(member.key) &&
                !keywords.patternProperties.some(([pattern]) => this.#search(pattern, member.key))
            ) {
                yield [additional, member.value];
            }
        }
    }

    /** `allOf`, `anyOf`, `oneOf`, `not`, and `if` with `then` and `else`. */
    #combined(id: number, keywords: Keywords, value: Held, deeper: number): Found | undefined {
        return (
            this.#firstOff(
                deeper,
                keywords.allOf.map((schema): Applied => [schema, value]),
            ) ??
            this.#counting(id, keywords, value, deeper) ??
            this.#conditioned(keywords, value, deeper)
        );
    }

    /**
     * `anyOf`, `oneOf` and `not`, which count how many of their schemas a value meets and so
     * answer as themselves.
     */
    #counting(id: number, keywords: Keywords, value: Held, deeper: number): Found | undefined {
        const meets = (schema: number): boolean => this.apply(schema, value, deeper) === undefined;
        const { anyOf, oneOf, not } = keywords;
        if (anyOf.length > 0 && !anyOf.some(meets)) {
            return off(id, 'anyOf', value);
        }
        if (oneOf.length > 0 && !exactlyOne(oneOf, meets)) {
            return off(id, 'oneOf', value);
        }
        if (not !== undefined && meets(not)) {
            return off(id, 'not', value);
        }
        return undefined;
    }

    /** `if`, and the value held to `then` where it meets it and to `else` where it does not. */
    #conditioned(keywords: Keywords, value: Held, deeper: number): Found | undefined {
        if (keywords.when === undefined) {
            return undefined;
        }
        const branch =
            this.apply(keywords.when, value, deeper) === undefined
                ? keywords.whenMet
                : keywords.otherwise;
        return branch === undefined ? undefined : this.apply(branch, value, deeper);
    }
}

/**
 * Whether exactly one of `schemas` is met, asking no more of them once a second one is, so that
 * the work spent stops there.
 */
function exactlyOne(schemas: readonly number[], meets: (schema: number) => boolean): boolean {
    let met = 0;
    for (const schema of schemas) {
        if (meets(schema)) {
            met += 1;
            if (met > 1) {
                return false;
            }
        }
    }
    // None met more than one, so one met where any did.
    return met !== 0;
}

/**
 * `prefixItems` and `items`: each item paired with the schema of its place, or past them with
 * the schema of every other, up to the first item no schema is for.
 */
function* itemsApplied(keywords: Keywords, items: readonly Held[]): Generator<Applied> {
    for (const [at, item] of items.entries()) {
        const schema = keywords.prefixItems[at] ?? keywords.items;
        if (schema === undefined) {
            return;
        }
        yield [schema, item];
    }
}

/** `properties`: the value of each member it names that the object has, in the order it names them. */
function* propertiesApplied(
    keywords: Keywords,
    lookUp: (name: string) => Held | undefined,
): Generator<Applied> {
    for (const [name, schema] of keywords.properties) {
        const member = lookUp(name);
        if (member !== undefined) {
            yield [schema, member];
        }
    }
}

/** `propertyNames`: each member's key, held as the string it is. */
function* namesApplied(keywords: Keywords, members: readonly Member[]): Generator<Applied> {
    const names = keywords.propertyNames;
    if (names === undefined) {
        return;
    }
    for (const member of members) {
        yield [names, { span: member.keySpan, said: { kind: 'string', text: member.key } }];
    }
}

/** `dependentSchemas`: the object itself, held to the schema of each member it has. */
function* dependentApplied(
    keywords: Keywords,
    has: (name: string) => boolean,
    value: Held,
): Generator<Applied> {
    for (const [name, schema] of keywords.dependentSchemas) {
        if (has(name)) {
            yield [schema, value];
        }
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
