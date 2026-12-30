// The words each language keeps for itself, each list written out from the source it cites, as the
// Rust crate writes them. `vectors/codegen/reserved/` holds each whole.

import { byBytes, lower } from '@nightworksio/lunarlight-shared';

import { type Casing, cased } from '@nightworksio/lunarlight-named';
import type { Language } from './escape.ts';

/**
 * What a name names, which decides the words it cannot be: `type` (a struct, class, interface,
 * trait, enum or type alias), `function` (a function, or a constant outside a type), `variable` (a
 * local variable or a parameter) or `member` (a field, a property, a method, an enum's case or a
 * type's constant). A PHP class cannot be called `string`, and a method can be called `list`; a
 * TypeScript property can be called `class`, and a variable cannot.
 */
export type Place = 'type' | 'function' | 'variable' | 'member';

/** Every place, in the order of their names. */
export const PLACES: readonly Place[] = ['function', 'member', 'type', 'variable'];

/**
 * Rust's keywords, from the Rust Reference's "Keywords" for edition 2024: the strict keywords and
 * the reserved ones, which no name may be but as a raw identifier. The weak keywords (`union`,
 * `raw`, `safe`, `macro_rules`) are names like any other. `_` is added, which the Reference's
 * "Identifiers" says is no identifier.
 */
const RUST = [
    'Self',
    '_',
    'abstract',
    'as',
    'async',
    'await',
    'become',
    'box',
    'break',
    'const',
    'continue',
    'crate',
    'do',
    'dyn',
    'else',
    'enum',
    'extern',
    'false',
    'final',
    'fn',
    'for',
    'gen',
    'if',
    'impl',
    'in',
    'let',
    'loop',
    'macro',
    'match',
    'mod',
    'move',
    'mut',
    'override',
    'priv',
    'pub',
    'ref',
    'return',
    'self',
    'static',
    'struct',
    'super',
    'trait',
    'true',
    'try',
    'type',
    'typeof',
    'unsafe',
    'unsized',
    'use',
    'virtual',
    'where',
    'while',
    'yield',
];

/** The keywords a raw identifier cannot be, from the Rust Reference's "Identifiers", and `_`. */
const RUST_NOT_RAW: ReadonlySet<string> = new Set(['Self', '_', 'crate', 'self', 'super']);

/** ECMAScript 2025's `ReservedWord` (section 12.7.2), which no binding may be. */
const ECMASCRIPT = [
    'await',
    'break',
    'case',
    'catch',
    'class',
    'const',
    'continue',
    'debugger',
    'default',
    'delete',
    'do',
    'else',
    'enum',
    'export',
    'extends',
    'false',
    'finally',
    'for',
    'function',
    'if',
    'import',
    'in',
    'instanceof',
    'new',
    'null',
    'return',
    'super',
    'switch',
    'this',
    'throw',
    'true',
    'try',
    'typeof',
    'var',
    'void',
    'while',
    'with',
    'yield',
];

/**
 * What strict mode code, which every module is, adds to them: the words section 12.7.2 keeps from
 * it, and `arguments` and `eval`, which section 13.1.1 keeps from a binding there.
 */
const ECMASCRIPT_STRICT = [
    'arguments',
    'eval',
    'implements',
    'interface',
    'let',
    'package',
    'private',
    'protected',
    'public',
    'static',
];

/**
 * The names TypeScript's checker refuses a class, an interface, an enum or a type alias (its
 * diagnostics 2414, 2427, 2431 and 2457): the predefined types.
 */
const TYPESCRIPT_TYPES = [
    'any',
    'bigint',
    'boolean',
    'never',
    'number',
    'object',
    'string',
    'symbol',
    'undefined',
    'unknown',
];

/**
 * The property names ECMAScript gives a meaning of their own: `__proto__` in an object literal sets
 * its prototype (Annex B.3.1), and a class field called `constructor` or a static one called
 * `prototype` is a syntax error (section 15.7.1).
 */
const ECMASCRIPT_MEMBERS = ['__proto__', 'constructor', 'prototype'];

/**
 * PHP's keywords and compile-time constants, from the PHP Manual's "List of Keywords", which none
 * of a class, a function or a constant may be. PHP reads them in any case.
 */
const PHP = [
    '__CLASS__',
    '__DIR__',
    '__FILE__',
    '__FUNCTION__',
    '__LINE__',
    '__METHOD__',
    '__NAMESPACE__',
    '__PROPERTY__',
    '__TRAIT__',
    '__halt_compiler',
    'abstract',
    'and',
    'array',
    'as',
    'break',
    'callable',
    'case',
    'catch',
    'class',
    'clone',
    'const',
    'continue',
    'declare',
    'default',
    'die',
    'do',
    'echo',
    'else',
    'elseif',
    'empty',
    'enddeclare',
    'endfor',
    'endforeach',
    'endif',
    'endswitch',
    'endwhile',
    'eval',
    'exit',
    'extends',
    'final',
    'finally',
    'fn',
    'for',
    'foreach',
    'function',
    'global',
    'goto',
    'if',
    'implements',
    'include',
    'include_once',
    'instanceof',
    'insteadof',
    'interface',
    'isset',
    'list',
    'match',
    'namespace',
    'new',
    'or',
    'print',
    'private',
    'protected',
    'public',
    'readonly',
    'require',
    'require_once',
    'return',
    'static',
    'switch',
    'throw',
    'trait',
    'try',
    'unset',
    'use',
    'var',
    'while',
    'xor',
    'yield',
];

/**
 * The names the PHP Manual's "Other reserved words" keeps from a class, an interface, a trait or an
 * enum, the two it reserves softly (`resource`, `numeric`) among them, with `enum`, `self` and
 * `parent`, which PHP refuses there too.
 */
const PHP_TYPES = [
    'bool',
    'enum',
    'false',
    'float',
    'int',
    'iterable',
    'mixed',
    'never',
    'null',
    'numeric',
    'object',
    'parent',
    'resource',
    'self',
    'string',
    'true',
    'void',
];

/**
 * Python's keywords, as `keyword.kwlist` lists them in Python 3.13, which no name may be, an
 * attribute's among them, and `__debug__`, which nothing may be assigned to. The soft keywords
 * (`match`, `case`, `type`, `_`) are names like any other.
 */
const PYTHON = [
    'False',
    'None',
    'True',
    '__debug__',
    'and',
    'as',
    'assert',
    'async',
    'await',
    'break',
    'class',
    'continue',
    'def',
    'del',
    'elif',
    'else',
    'except',
    'finally',
    'for',
    'from',
    'global',
    'if',
    'import',
    'in',
    'is',
    'lambda',
    'nonlocal',
    'not',
    'or',
    'pass',
    'raise',
    'return',
    'try',
    'while',
    'with',
    'yield',
];

/** The words a name in `place` cannot be, unordered. */
function kept(language: Language, place: Place): readonly string[] {
    switch (language) {
        case 'rust':
            return RUST;
        case 'python':
            return PYTHON;
        case 'typescript':
            if (place === 'member') {
                return ECMASCRIPT_MEMBERS;
            }
            return place === 'type'
                ? [...ECMASCRIPT, ...ECMASCRIPT_STRICT, ...TYPESCRIPT_TYPES]
                : [...ECMASCRIPT, ...ECMASCRIPT_STRICT];
        case 'php':
            switch (place) {
                case 'type':
                    return [...PHP, ...PHP_TYPES];
                case 'function':
                    return PHP;
                // A variable is `$this` in that case alone: PHP's variables keep their case.
                case 'variable':
                    return ['this'];
                case 'member':
                    return ['class'];
            }
    }
}

/** Every word a name in `place` cannot be, in the order of their bytes. */
export function reserved(language: Language, place: Place): string[] {
    return [...kept(language, place)].sort(byBytes);
}

/**
 * Whether `word` cannot be a name in `place`. PHP's keywords are read in any case of ASCII, so
 * `Class` is one and `brea\u212a`, with a Kelvin sign, is not; the other languages' only as they
 * are written.
 */
export function isReserved(language: Language, word: string, place: Place): boolean {
    const folded = language === 'php' && place !== 'variable';
    const asked = folded ? lower(word) : word;
    return kept(language, place).some((one) => (folded ? lower(one) : one) === asked);
}

/**
 * `word`, written so that it can be a name in `place`: as it is where it is not reserved there, and
 * otherwise as a raw identifier in Rust (`r#type`), or with `_` after it (`class_`), as PEP 8
 * writes it and as Rust does where a raw identifier cannot be (`self_`).
 */
export function unreserved(language: Language, word: string, place: Place): string {
    if (!isReserved(language, word, place)) {
        return word;
    }
    return language === 'rust' && !RUST_NOT_RAW.has(word) ? `r#${word}` : `${word}_`;
}

/**
 * `text` as a name in `place`: its words joined in `casing`, with `_` before it where it starts
 * with a digit, and kept clear of the words the language reserves there. `undefined` where `text`
 * holds no ASCII letter or digit, and in kebab case, whose `-` no language here takes in a name.
 *
 * ```ts
 * identifier('rust', 'Type', 'snake', 'member'); // 'r#type'
 * ```
 */
export function identifier(
    language: Language,
    text: string,
    casing: Casing,
    place: Place,
): string | undefined {
    const name = cased(text, casing);
    if (casing === 'kebab' || name === '') {
        return undefined;
    }
    return spelled(language, name, place);
}

/**
 * `name`, a name already cased that holds a word, as a name in `place`: with `_` before it where it
 * starts with a digit, and kept clear of the words the language reserves there. A generator that
 * names a text it knows holds a word calls it, as {@link identifier} does once it has the words.
 */
export function spelled(language: Language, name: string, place: Place): string {
    return unreserved(language, /^\d/.test(name) ? `_${name}` : name, place);
}
