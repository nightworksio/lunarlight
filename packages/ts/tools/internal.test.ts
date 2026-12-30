// The check of tools/internal.ts over every package's source, and over two packages written here
// that reach each other's left-out names in each way it finds.
import { join, relative } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

import { here, reached, sources } from './internal.ts';

/** The sources `files` hold, by their paths under the packages, read as one program. */
function written(
    files: Readonly<Record<string, string>>,
): [readonly ts.SourceFile[], ts.TypeChecker] {
    const options: ts.CompilerOptions = {
        strict: true,
        target: ts.ScriptTarget.ES2023,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        allowImportingTsExtensions: true,
        noEmit: true,
    };
    const host = ts.createCompilerHost(options);
    const held = (path: string): string | undefined => files[relative(here, path)];
    const file = host.getSourceFile.bind(host);
    host.getSourceFile = (path, version) => {
        const text = held(path);
        return text === undefined
            ? file(path, version)
            : ts.createSourceFile(path, text, version, true);
    };
    host.fileExists = (path) => held(path) !== undefined || ts.sys.fileExists(path);
    host.readFile = (path) => held(path) ?? ts.sys.readFile(path);
    host.directoryExists = (path) =>
        Object.keys(files).some((name) => join(here, name).startsWith(`${path}/`)) ||
        ts.sys.directoryExists(path);
    const program = ts.createProgram(
        Object.keys(files).map((path) => join(here, path)),
        options,
        host,
    );
    const own = program.getSourceFiles().filter((source) => held(source.fileName) !== undefined);
    return [own, program.getTypeChecker()];
}

test('each way one package reaches what another leaves out, or its own declarations name it, is found', () => {
    const [files, checker] = written({
        'a/src/index.ts': [
            'export class A {',
            '    readonly n: number;',
            '    /** @internal */',
            '    constructor(n: number) {',
            '        this.n = n;',
            '    }',
            '    /** @internal */',
            '    hidden(): number {',
            '        return this.n;',
            '    }',
            '    shown(): number {',
            '        return this.n;',
            '    }',
            '}',
            '/** @internal */',
            'export interface Inner {',
            '    readonly n: number;',
            '}',
            'export function open(inner: Inner): number {',
            '    const kept: Inner = inner;',
            '    return kept.n;',
            '}',
            'export { type Inner as Again };',
            '/** @internal */',
            'export function alone(inner: Inner): number {',
            '    return inner.n;',
            '}',
            '/** @internal */',
            'export const secret = 1;',
            'export type Of = typeof secret;',
            'export const value: Inner = { n: secret };',
            'export class Impl implements Inner {',
            '    readonly n: number = 1;',
            '    #held: Inner | undefined;',
            '    private kept: Inner | undefined;',
            '}',
            'function local(inner: Inner): number {',
            '    return inner.n;',
            '}',
            'export const read: number = local(value);',
            'export interface Face {',
            '    face(): number;',
            '    side?(): number;',
            '}',
            'export class Faced implements Face {',
            '    /** @internal */',
            '    face(): number {',
            '        return 1;',
            '    }',
            '    /** @internal */',
            '    side(): number {',
            '        return 2;',
            '    }',
            '}',
            '',
        ].join('\n'),
        'b/src/index.ts': [
            "import { A, alone, secret } from '../../a/src/index.ts';",
            'export class B extends A {}',
            'export class C extends A {',
            '    constructor() {',
            '        super(secret);',
            '    }',
            '}',
            'export const made: number = new A(1).hidden() + new A(2).shown() + alone({ n: 3 });',
            '',
        ].join('\n'),
    });
    expect(reached(files, checker)).toEqual([
        'a/src/index.ts:19 declares with Inner, marked at a/src/index.ts:16',
        'a/src/index.ts:23 exports Again, marked at a/src/index.ts:16',
        'a/src/index.ts:30 declares with secret, marked at a/src/index.ts:29',
        'a/src/index.ts:31 declares with Inner, marked at a/src/index.ts:16',
        'a/src/index.ts:32 declares with Inner, marked at a/src/index.ts:16',
        'a/src/index.ts:47 leaves out face, which Face asks for, marked at a/src/index.ts:47',
        'b/src/index.ts:1 calls alone, marked at a/src/index.ts:25',
        'b/src/index.ts:1 calls secret, marked at a/src/index.ts:29',
        'b/src/index.ts:2 extends A, marked at a/src/index.ts:4',
        'b/src/index.ts:5 calls secret, marked at a/src/index.ts:29',
        'b/src/index.ts:5 makes super, marked at a/src/index.ts:4',
        'b/src/index.ts:8 calls alone, marked at a/src/index.ts:25',
        'b/src/index.ts:8 calls hidden, marked at a/src/index.ts:8',
        'b/src/index.ts:8 makes A, marked at a/src/index.ts:4',
        'b/src/index.ts:8 makes A, marked at a/src/index.ts:4',
    ]);
});

test(
    'no package reaches what is left out of the declarations of another or of its own',
    { timeout: 600_000 },
    () => {
        const [files, checker] = sources();
        expect(files.length).toBeGreaterThan(100);
        expect(reached(files, checker)).toEqual([]);
    },
);
