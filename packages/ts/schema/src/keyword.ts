// The keywords taken, where each holds schemas, and the types `type` names.

/** The dialect a schema is read as, which `$schema` may name, with or without an empty fragment. */
export const DIALECT = 'https://json-schema.org/draft/2020-12/schema';

/**
 * Every keyword a schema may use, in the order a check applies them, those that assert nothing
 * after.
 *
 * It is every keyword of the 2020-12 vocabularies but `$dynamicRef`, `$dynamicAnchor`,
 * `$vocabulary`, `unevaluatedItems` and `unevaluatedProperties`. A schema that uses any other
 * keyword, one of those five, a misspelling or one of an older dialect, is refused by its name,
 * since a keyword passed over is a promise that silently checks nothing.
 */
export const KEYWORDS: readonly string[] = [
    '$ref',
    'type',
    'const',
    'enum',
    'multipleOf',
    'maximum',
    'exclusiveMaximum',
    'minimum',
    'exclusiveMinimum',
    'maxLength',
    'minLength',
    'pattern',
    'maxItems',
    'minItems',
    'uniqueItems',
    'prefixItems',
    'items',
    'contains',
    'minContains',
    'maxContains',
    'maxProperties',
    'minProperties',
    'required',
    'dependentRequired',
    'properties',
    'patternProperties',
    'additionalProperties',
    'propertyNames',
    'dependentSchemas',
    'allOf',
    'anyOf',
    'oneOf',
    'not',
    'if',
    'then',
    'else',
    '$schema',
    '$id',
    '$anchor',
    '$defs',
    '$comment',
    'title',
    'description',
    'default',
    'deprecated',
    'readOnly',
    'writeOnly',
    'examples',
    'format',
    'contentEncoding',
    'contentMediaType',
    'contentSchema',
];

/**
 * Where a keyword holds schemas, and how many: none, its value being data, a number, a name or
 * words; one; a list of them, which is never empty; or an object whose members' values are
 * schemas, by names that are not keywords.
 */
export type Holds = 'nothing' | 'one' | 'list' | 'named';

const HOLDING: ReadonlyMap<string, Holds> = new Map<string, Holds>([
    ['not', 'one'],
    ['if', 'one'],
    ['then', 'one'],
    ['else', 'one'],
    ['items', 'one'],
    ['contains', 'one'],
    ['additionalProperties', 'one'],
    ['propertyNames', 'one'],
    ['contentSchema', 'one'],
    ['allOf', 'list'],
    ['anyOf', 'list'],
    ['oneOf', 'list'],
    ['prefixItems', 'list'],
    ['$defs', 'named'],
    ['properties', 'named'],
    ['patternProperties', 'named'],
    ['dependentSchemas', 'named'],
]);

/** Where `keyword` holds schemas. A keyword that is not taken holds none. */
export function holds(keyword: string): Holds {
    return HOLDING.get(keyword) ?? 'nothing';
}

/** Whether `keyword` is taken. */
export function taken(keyword: string): boolean {
    return KEYWORDS.includes(keyword);
}

/** The types `type` names, each a bit of a set. */
export const TYPES: readonly (readonly [string, number])[] = [
    ['null', 1],
    ['boolean', 2],
    ['object', 4],
    ['array', 8],
    ['number', 16],
    ['string', 32],
    ['integer', 64],
];
