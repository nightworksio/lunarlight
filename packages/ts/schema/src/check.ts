// A value held to a schema, and the first place it is off or every place it is, as the Rust crate
// finds them.
//
// The keywords of a schema are applied in one order, the order of `KEYWORDS`, and the members and
// items of a value in the order they are written, so the place a value is first off is the same in
// every language. A keyword that applies schemas to parts of the value, or to the value itself,
// answers with the place found within them; one that counts how many of its schemas a value meets,
// `anyOf`, `oneOf`, `not` and `contains`, answers as itself.
//
// Every place a value is off is found by walking it from its root, each part held to the schemas
// that apply there, in the order a check applies them. A place is off by the first keyword it does
// not meet of those that speak of the value itself, and a member that has to be there and is not is
// a place of its own, so each place is named once, with one reason.
//
// Where a part of the value is, is held on the way down as a link to the part it is in, and written
// as a pointer only once a place is off, the bytes written spent as work. So a value that is deep or
// wide and meets its schema costs no pointer.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { type JsonError, Pointer, parse } from '@nightworksio/lunarlight-json';

import type { Keywords, Schema } from './compile.ts';
import { SchemaError } from './error.ts';
import { held } from './found.ts';
import type { Limits } from './limits.ts';
import type { Decimal } from './number.ts';
import type { Regex } from './regex.ts';
import { characters, equal, type Held, heldOf, type Member, type Said, textCost } from './value.ts';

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

/**
 * A place of a value that is off its schema: where it is in the value, as a JSON Pointer, and the
 * keyword it does not meet there.
 *
 * The failure names the value by its bytes alone. The pointer is made of the value's own keys,
 * which are whoever wrote the value's to choose and may be theirs to keep, so it is read as
 * {@link Unmet.pointer} alone: neither `toString` nor `toJSON` writes it, and it is no property an
 * inspector lists.
 */
export class Unmet {
    readonly #pointer: string;
    /**
     * The keyword the place does not meet, where it is in the schema, and the bytes of the value
     * that do not meet it: those of the object that lacks it, for a member that is not there.
     */
    readonly failure: Failure;

    /** @internal */
    constructor(pointer: string, failure: Failure) {
        this.#pointer = pointer;
        this.failure = failure;
    }

    /**
     * The JSON Pointer of the place in the value checked, as RFC 6901 writes one: empty for the
     * value itself, `/items/0/name` for a member within it. A member that has to be there and is
     * not is named by the pointer it would have.
     *
     * It holds the value's own keys. It is what whoever sent the value is answered with, and is
     * not for a log.
     */
    get pointer(): string {
        return this.#pointer;
    }

    /** The failure alone, as {@link Failure} writes itself. */
    toString(): string {
        return this.failure.toString();
    }

    /** How long its pointer is, in bytes of UTF-8, and its failure: never the pointer's text. */
    toJSON(): { readonly pointerBytes: number; readonly failure: Failure } {
        return { pointerBytes: utf8(this.#pointer).length, failure: this.failure };
    }
}

/**
 * Where a part of the value is: the part it is in, and its key or its index there. Nothing where it
 * is the value itself. A step into the value makes one link and copies nothing.
 */
interface Place {
    readonly within: Place | undefined;
    readonly step: string | number;
}

/** `place` as a JSON Pointer, from the value itself down. */
function pointerOf(place: Place | undefined): Pointer {
    return place === undefined ? Pointer.root() : pointerOf(place.within).child(String(place.step));
}

/** Every place a value is off its schema, up to as many as were asked for. */
export class Every {
    /**
     * The places, in the order the check finds them: a value before its parts, the members a
     * schema names in the order it names them, any other member and each item in the order the
     * value writes them.
     */
    readonly places: readonly Unmet[];
    /** Whether the value is off at a place more than were asked for, which the check stopped at. */
    readonly cut: boolean;

    /** @internal */
    constructor(places: readonly Unmet[], cut: boolean) {
        this.places = places;
        this.cut = cut;
    }

    /** Whether the value meets the schema: it is off at no place. */
    get holds(): boolean {
        return this.places.length === 0 && !this.cut;
    }
}

/** What a walk throws to stop at a place more than were asked for. */
class Full extends Error {}

/** Where a value was found off, before its place is written out. */
interface Found {
    readonly id: number;
    readonly keyword: string;
    readonly span: readonly [number, number];
}

/** What a check that applies more schemas within each other than `limits` take is refused for. */
function tooDeep(limits: Limits): SchemaError {
    return new SchemaError('too_deep', {}, { what: 'nesting', limit: limits.mostNesting() });
}

/** The value `text` is, read as JSON within the limits of `schema`. */
function read(schema: Schema, text: string): Held {
    try {
        return heldOf(parse(text, schema.limits().json()).root());
    } catch (error) {
        // Reading a text throws nothing but why it is no JSON.
        throw SchemaError.json(error as JsonError, undefined, schema.limits());
    }
}

/** `found`, with its place in `schema` written out. */
function failed(schema: Schema, found: Found): Failure {
    const [document, at] = schema.place(found.id);
    return new Failure(
        document,
        (found.keyword === 'false' ? at : at.child(found.keyword)).toString(),
        found.keyword,
        found.span,
    );
}

/** @internal `text` held to `schema`, as {@link Schema.check} says. */
export function checked(schema: Schema, text: string): Failure | undefined {
    const found = new Run(schema, 0).apply(schema.entry, read(schema, text), 1);
    return found === undefined ? undefined : failed(schema, found);
}

/** @internal Every place `text` is off `schema`, as {@link Schema.checkEvery} says. */
export function checkedEvery(schema: Schema, text: string, most: number): Every {
    const run = new Run(schema, most);
    let cut = false;
    try {
        run.gather(schema.entry, read(schema, text), undefined, 1);
    } catch (error) {
        if (!(error instanceof Full)) {
            throw error;
        }
        cut = true;
    }
    const places = [...run.noted()].map(
        ([pointer, found]) => new Unmet(pointer, failed(schema, found)),
    );
    return new Every(places, cut);
}

/**
 * A bound a number is held to: its keyword, the number where the schema has one, and whether a
 * value's order against it passes it.
 */
type Bound = readonly [string, Decimal | undefined, (order: number) => boolean];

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

/** One check, the work it has done, and the places a walk found off so far. */
class Run {
    readonly #schema: Schema;
    readonly #most: number;
    readonly #noted = new Map<string, Found>();
    #work = 0;

    /** A check of `schema`, whose walk names `most` places at most. */
    constructor(schema: Schema, most: number) {
        this.#schema = schema;
        this.#most = most;
    }

    /** The places a walk found off, each by its pointer, in the order it found them. */
    noted(): ReadonlyMap<string, Found> {
        return this.#noted;
    }

    /**
     * Keeps `found` as why `place` is off, unless the place has a reason already. The pointer of
     * the place is written here and nowhere before, and its bytes are spent as work, whether or not
     * it is kept. Throws {@link Full} where it would be a place more than were asked for.
     */
    #note(place: Place | undefined, found: Found): void {
        const pointer = pointerOf(place).toString();
        this.#spend(utf8(pointer).length);
        if (this.#noted.has(pointer)) {
            return;
        }
        if (this.#noted.size >= this.#most) {
            throw new Full();
        }
        this.#noted.set(pointer, found);
    }

    /**
     * The schema `id` applied to `value`, which is at `place`, `depth` schemas deep: what it
     * refers to, then the value itself, then its parts, then what `allOf` and `if` hold it to.
     */
    gather(id: number, value: Held, place: Place | undefined, depth: number): void {
        this.#spend(1);
        if (depth > this.#schema.limits().mostNesting()) {
            throw tooDeep(this.#schema.limits());
        }
        const keywords = this.#schema.compiled[id];
        if (keywords === false) {
            this.#note(place, off(id, 'false', value));
            return;
        }
        if (keywords === undefined || keywords === true) {
            return;
        }
        const deeper = depth + 1;
        if (keywords.reference !== undefined) {
            this.gather(keywords.reference, value, place, deeper);
        }
        const own = this.#own(id, keywords, value, deeper);
        if (own !== undefined) {
            this.#note(place, own);
        }
        const said = value.said;
        if (said.kind === 'array') {
            this.#items(keywords, said.items, place, deeper);
        }
        if (said.kind === 'object') {
            this.#members(id, keywords, said, value, place, deeper);
        }
        for (const schema of keywords.allOf) {
            this.gather(schema, value, place, deeper);
        }
        const branch = this.#branch(keywords, value, deeper);
        if (branch !== undefined) {
            this.gather(branch, value, place, deeper);
        }
    }

    /**
     * The first keyword of the schema `id` that `value` itself does not meet, of those that speak
     * of the value and not of a part of it: `type`, `const` and `enum`, those of its kind, a
     * number's, a string's, an array's count and `contains`, an object's count, then `anyOf`,
     * `oneOf` and `not`, and `format` where it asserts.
     */
    #own(id: number, keywords: Keywords, value: Held, deeper: number): Found | undefined {
        return (
            this.#asserted(id, keywords, value) ??
            this.#ownOfKind(id, keywords, value, deeper) ??
            this.#counting(id, keywords, value, deeper) ??
            this.#formatted(id, keywords, value)
        );
    }

    /** The keywords of the kind of value `value` is that speak of the value itself. */
    #ownOfKind(id: number, keywords: Keywords, value: Held, deeper: number): Found | undefined {
        const said = value.said;
        switch (said.kind) {
            case 'number':
                return this.#numbered(id, keywords, said.number, value);
            case 'string':
                return this.#stringed(id, keywords, said.text, said.characters, value);
            case 'array':
                return (
                    this.#counted(id, keywords, said.items, value) ??
                    this.#contained(id, keywords, said.items, value, deeper)
                );
            case 'object':
                return sized(id, keywords, said.members, value);
            case 'null':
            case 'boolean':
                return undefined;
        }
    }

    /**
     * Each item of an array at `place`, held to the schema of its place in `prefixItems`, or past
     * them to `items`.
     */
    #items(
        keywords: Keywords,
        items: readonly Held[],
        place: Place | undefined,
        deeper: number,
    ): void {
        let at = 0;
        for (const [schema, item] of itemsApplied(keywords, items)) {
            this.gather(schema, item, { within: place, step: at }, deeper);
            at += 1;
        }
    }

    /**
     * The members of the object `value` at `place`: those it has to have and has not, each a
     * place of its own, then each it has, held to what applies to it, `properties`,
     * `patternProperties`, `additionalProperties` and, for its key, `propertyNames`, and then the
     * object to each of `dependentSchemas` whose member it has.
     */
    #members(
        id: number,
        keywords: Keywords,
        { members, byKey }: Extract<Said, { kind: 'object' }>,
        value: Held,
        place: Place | undefined,
        deeper: number,
    ): void {
        this.#required(id, keywords, byKey, value, place);
        this.#dependentRequired(id, keywords, byKey, value, place);
        this.#named(keywords, members, byKey, place, deeper);
        this.#rest(keywords, members, place, deeper);
        for (const [name, schema] of keywords.dependentSchemas) {
            if (this.#member(byKey, name) !== undefined) {
                this.gather(schema, value, place, deeper);
            }
        }
    }

    /**
     * The member `name` of an object whose members are `byKey`, the name's characters spent for
     * looking it up, at least one. A name of the schema is counted here, and what counting it costs
     * is no more than what is then spent.
     */
    #member(byKey: ReadonlyMap<string, Held>, name: string): Held | undefined {
        this.#spend(textCost(characters(name)));
        return byKey.get(name);
    }

    /** Each member `required` names and the object `value` at `place` has not, a place each. */
    #required(
        id: number,
        keywords: Keywords,
        byKey: ReadonlyMap<string, Held>,
        value: Held,
        place: Place | undefined,
    ): void {
        for (const name of keywords.required) {
            if (this.#member(byKey, name) === undefined) {
                this.#note({ within: place, step: name }, off(id, 'required', value));
            }
        }
    }

    /**
     * Each member the object `value` at `place` has not and a member it has needs, by
     * `dependentRequired`, a place of its own.
     */
    #dependentRequired(
        id: number,
        keywords: Keywords,
        byKey: ReadonlyMap<string, Held>,
        value: Held,
        place: Place | undefined,
    ): void {
        for (const [name, needs] of keywords.dependentRequired) {
            if (this.#member(byKey, name) === undefined) {
                continue;
            }
            for (const need of needs) {
                if (this.#member(byKey, need) === undefined) {
                    this.#note({ within: place, step: need }, off(id, 'dependentRequired', value));
                }
            }
        }
    }

    /**
     * Each member of the object at `place` that `properties` names, held to its schema, and then
     * each member to the schema of every pattern of `patternProperties` that finds its key.
     */
    #named(
        keywords: Keywords,
        members: readonly Member[],
        byKey: ReadonlyMap<string, Held>,
        place: Place | undefined,
        deeper: number,
    ): void {
        for (const [name, schema] of keywords.properties) {
            const member = this.#member(byKey, name);
            if (member !== undefined) {
                this.gather(schema, member, { within: place, step: name }, deeper);
            }
        }
        for (const member of members) {
            for (const [pattern, schema] of keywords.patternProperties) {
                if (this.#search(pattern, member.key, member.keyCharacters)) {
                    this.gather(schema, member.value, { within: place, step: member.key }, deeper);
                }
            }
        }
    }

    /**
     * `additionalProperties` over each member of the object at `place` that nothing names and no
     * pattern meets, and `propertyNames` over each member's key, which is off at its member's place.
     */
    #rest(
        keywords: Keywords,
        members: readonly Member[],
        place: Place | undefined,
        deeper: number,
    ): void {
        const additional = keywords.additionalProperties;
        if (additional !== undefined) {
            for (const member of members) {
                // Looked up among the names at once, and spent as a lookup.
                this.#spend(textCost(member.keyCharacters));
                const named =
                    keywords.named.has(member.key) ||
                    keywords.patternProperties.some(([pattern]) =>
                        this.#search(pattern, member.key, member.keyCharacters),
                    );
                if (!named) {
                    this.gather(
                        additional,
                        member.value,
                        { within: place, step: member.key },
                        deeper,
                    );
                }
            }
        }
        let at = 0;
        for (const [schema, key] of namesApplied(keywords, members)) {
            const found = this.apply(schema, key, deeper);
            if (found !== undefined) {
                this.#note({ within: place, step: held(members, at).key }, found);
            }
            at += 1;
        }
    }

    /** `cost` more work done, refused past the limit. */
    #spend(cost: number): void {
        this.#work += cost;
        if (this.#work > this.#schema.limits().mostWork()) {
            throw new SchemaError('too_much', {}, { limit: this.#schema.limits().mostWork() });
        }
    }

    /**
     * Whether `regex` is found in `text`, which has `length` characters, its cost spent first: its
     * cost for each character and one.
     */
    #search(regex: Regex, text: string, length: number): boolean {
        this.#spend((length + 1) * regex.cost());
        return regex.search(text);
    }

    /**
     * Whether `one` and `other` are equal, what comparing each pair of values and finding each
     * member costs spent as work.
     */
    #equal(one: Held, other: Held): boolean {
        return equal(one, other, (cost) => {
            this.#spend(cost);
        });
    }

    /** The schema `id` applied to `value`, `depth` schemas deep. */
    apply(id: number, value: Held, depth: number): Found | undefined {
        this.#spend(1);
        if (depth > this.#schema.limits().mostNesting()) {
            throw tooDeep(this.#schema.limits());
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
        this.#spend(said.characters + 1);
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
                return this.#numbered(id, keywords, said.number, value);
            case 'string':
                return this.#stringed(id, keywords, said.text, said.characters, value);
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
     * no value but a string, so it is looked up among the strings at once, as one pair compared, and
     * spent as its characters: a value of many strings held to an `enum` of many is checked in time
     * that does not grow with how many it lists.
     */
    #enumerates(values: readonly Held[], strings: ReadonlySet<string>, value: Held): boolean {
        const { said } = value;
        if (said.kind === 'string') {
            this.#spend(textCost(said.characters));
            return strings.has(said.text);
        }
        return values.some((one) => this.#equal(one, value));
    }

    /**
     * The keywords of a string, which has `length` characters, counted as it was read: its length,
     * and `pattern`.
     */
    #stringed(
        id: number,
        keywords: Keywords,
        text: string,
        length: number,
        value: Held,
    ): Found | undefined {
        if (keywords.maxLength !== undefined && length > keywords.maxLength) {
            return off(id, 'maxLength', value);
        }
        if (keywords.minLength !== undefined && length < keywords.minLength) {
            return off(id, 'minLength', value);
        }
        if (keywords.pattern !== undefined && !this.#search(keywords.pattern, text, length)) {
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
        const lookUp = (name: string): Held | undefined => this.#member(byKey, name);
        const has = (name: string): boolean => lookUp(name) !== undefined;
        return (
            sized(id, keywords, members, value) ??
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
                if (this.#search(pattern, member.key, member.keyCharacters)) {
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
            this.#spend(textCost(member.keyCharacters));
            if (
                !keywords.named.has(member.key) &&
                !keywords.patternProperties.some(([pattern]) =>
                    this.#search(pattern, member.key, member.keyCharacters),
                )
            ) {
                yield [additional, member.value];
            }
        }
    }

    /**
     * The keywords of a number. Each one asked spends the number's significant digits, at least
     * one, as dividing it or comparing it reads each of them.
     */
    #numbered(id: number, keywords: Keywords, number: Decimal, value: Held): Found | undefined {
        const cost = number.cost();
        if (keywords.multipleOf !== undefined) {
            this.#spend(cost);
            if (!number.isMultipleOf(keywords.multipleOf)) {
                return off(id, 'multipleOf', value);
            }
        }
        const bounds: readonly Bound[] = [
            ['maximum', keywords.maximum, (order) => order > 0],
            ['exclusiveMaximum', keywords.exclusiveMaximum, (order) => order >= 0],
            ['minimum', keywords.minimum, (order) => order < 0],
            ['exclusiveMinimum', keywords.exclusiveMinimum, (order) => order <= 0],
        ];
        for (const [keyword, bound, passes] of bounds) {
            if (bound !== undefined) {
                this.#spend(cost);
                if (passes(number.compare(bound))) {
                    return off(id, keyword, value);
                }
            }
        }
        return undefined;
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
        const branch = this.#branch(keywords, value, deeper);
        return branch === undefined ? undefined : this.apply(branch, value, deeper);
    }

    /**
     * The schema `value` is held to by `if`, where the schema has one: `then` where it meets the
     * condition and `else` where it does not, and none where the one it would be held to is not
     * written.
     */
    #branch(keywords: Keywords, value: Held, deeper: number): number | undefined {
        if (keywords.when === undefined) {
            return undefined;
        }
        return this.apply(keywords.when, value, deeper) === undefined
            ? keywords.whenMet
            : keywords.otherwise;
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
        yield [
            names,
            {
                span: member.keySpan,
                said: { kind: 'string', text: member.key, characters: member.keyCharacters },
            },
        ];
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

/** How many members an object has. */
function sized(
    id: number,
    keywords: Keywords,
    members: readonly Member[],
    value: Held,
): Found | undefined {
    const length = members.length;
    if (keywords.maxProperties !== undefined && length > keywords.maxProperties) {
        return off(id, 'maxProperties', value);
    }
    if (keywords.minProperties !== undefined && length < keywords.minProperties) {
        return off(id, 'minProperties', value);
    }
    return undefined;
}
