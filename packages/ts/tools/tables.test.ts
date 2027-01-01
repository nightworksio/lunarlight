// A package holds itself to its crate's constants by reading them (AGENTS.md, rule 4).
//
// A bound, a name or a list that a crate declares as a public constant is written again in its
// package, and nothing but a test holds the two together. A unit test of the crate writes its
// constants into `tables.json` at its root, and a test of the package reads them there with
// `tables`. So a crate that has a package and declares a public constant has that file, and a test
// of the package reads it: a constant changed in the crate then fails the package's test, where one
// written again in the test would pass.
//
// A crate that writes the file has a test of its package read it too, whatever it declares: a table
// nobody reads holds nothing together. The architecture tests ask every crate with a package for
// the file, but the few that declare no public constant.
//
// A crate's `MESSAGES` is the text of its catalog's files, which its package writes from the catalog
// and never again, so it is no constant of these.
//
// The rule asks for the file and for a test that reads it, and not for each constant in it: which
// of a crate's constants its package repeats is the package's to say, in the test that reads them.
import { existsSync, globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { components, repository } from './files.ts';

const here = join(import.meta.dirname, '..');

/**
 * The public constants a Rust source declares, each by its name: a `pub const` of a module or of a
 * type, named in capitals. One a crate keeps to itself, `const` or `pub(crate) const`, is none, and
 * neither is a `pub const fn`, nor `MESSAGES`, the crate's catalog.
 */
export function constants(rust: string): string[] {
    return [...rust.matchAll(/^[ \t]*pub const (?!MESSAGES:)([A-Z][A-Z0-9_]*):/gm)].flatMap(
        (declared) => declared[1] ?? [],
    );
}

/** Whether the source of a test reads the tables of the crate of `component`. */
export function reads(source: string, component: string): boolean {
    return source.includes(`tables('${component}')`);
}

/**
 * What the package of `component` owes its crate, as a sentence, or nothing where it owes nothing:
 * `declared` are the public constants of the crate, `written` is whether the crate has a
 * `tables.json`, and `tests` the source of each file of the package's tests.
 */
export function owed(
    component: string,
    declared: readonly string[],
    written: boolean,
    tests: readonly string[],
): string | undefined {
    if (written) {
        return tests.some((source) => reads(source, component))
            ? undefined
            : `no test of ${component} reads the tables.json of its crate`;
    }
    const [first] = declared;
    return first === undefined
        ? undefined
        : `lunarlight-${component} declares ${first} and has no tables.json to read`;
}

test('a public constant is found by its name, in a module or in a type', () => {
    const rust = [
        '/// The most bytes read.',
        'pub const MOST_BYTES: usize = 1024;',
        'impl Tag {',
        '    pub const LEAST_1: u8 = 1;',
        '    pub const ALL: [Self; 2] = [Self::One, Self::Two];',
        '}',
    ];
    expect(constants(rust.join('\n'))).toEqual(['MOST_BYTES', 'LEAST_1', 'ALL']);
});

test.each([
    'const MOST_BYTES: usize = 1024;',
    'pub(crate) const MOST_BYTES: usize = 1024;',
    'pub(super) const MOST_BYTES: usize = 1024;',
    'pub const fn most() -> usize { 1024 }',
    'pub static MOST_BYTES: usize = 1024;',
    '/// As `pub const MOST_BYTES: usize` says.',
    'let said = "pub const MOST_BYTES: usize";',
    'pub const most: usize = 1024;',
    'pub const MESSAGES: [(&str, &str); 3] = [',
])('%s declares no public constant', (line) => {
    expect(constants(`${line}\n    ${line}`)).toEqual([]);
});

test('a test reads the tables of its own crate, and of no other', () => {
    const source = "const crate = tables('http');";
    expect(reads(source, 'http')).toBe(true);
    expect(reads(source, 'ht')).toBe(false);
    expect(reads(source, 'http-client')).toBe(false);
    expect(reads("const crate = tables('http-client');", 'http')).toBe(false);
    expect(reads('// the tables of http', 'http')).toBe(false);
});

test('a package owes nothing to a crate that declares no public constant and writes no tables', () => {
    expect(owed('clock', [], false, [])).toBeUndefined();
    expect(owed('clock', [], false, ['const a = 1;'])).toBeUndefined();
});

test('a crate that declares a public constant owes its package a tables.json', () => {
    expect(owed('pace', ['TRIES', 'MOST'], false, ["tables('pace')"])).toBe(
        'lunarlight-pace declares TRIES and has no tables.json to read',
    );
});

test('a package owes a crate that writes its tables a test that reads them', () => {
    const said = 'no test of pace reads the tables.json of its crate';
    expect(owed('pace', ['TRIES'], true, [])).toBe(said);
    expect(owed('pace', ['TRIES'], true, ['const a = 1;', "tables('backoff')"])).toBe(said);
    expect(owed('pace', ['TRIES'], true, ['const a = 1;', "tables('pace')"])).toBeUndefined();
});

test('the tables of a crate that declares no public constant are read too', () => {
    expect(owed('hls', [], true, ['const a = 1;'])).toBe(
        'no test of hls reads the tables.json of its crate',
    );
    expect(owed('hls', [], true, ["tables('hls')"])).toBeUndefined();
});

test('a package whose crate declares a public constant reads its tables in a test', () => {
    const held = components.filter((component) =>
        existsSync(join(repository, 'crates', `lunarlight-${component}`, 'src')),
    );
    expect(held.length).toBeGreaterThan(40);
    const crates = held.map((component) => {
        const crate = join(repository, 'crates', `lunarlight-${component}`);
        return {
            component,
            declared: globSync('src/**/*.rs', { cwd: crate })
                .sort()
                .flatMap((path) => constants(readFileSync(join(crate, path), 'utf8'))),
            written: existsSync(join(crate, 'tables.json')),
            tests: globSync('test/**/*.ts', { cwd: join(here, component) }).map((path) =>
                readFileSync(join(here, component, path), 'utf8'),
            ),
        };
    });
    expect(crates.filter(({ declared }) => declared.length > 0).length).toBeGreaterThan(30);
    const found = crates.flatMap(
        ({ component, declared, written, tests }) =>
            owed(component, declared, written, tests) ?? [],
    );
    expect(found).toEqual([]);
});
