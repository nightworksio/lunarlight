// No package writes a header into a request it makes past http's check (AGENTS.md, rule 4: the
// Rust crate holds a request with a header that cannot be written as one that no client sends).
//
// A request is an object with a `method` and a `mostBytes`: a refusal may name the bound an answer
// was read within, but only `HttpRequest` has a method beside it. Every such object literal under a
// package's `src/` is read with the TypeScript compiler. A package above http writes one only as
// what it hands to http's `httpRequest`, which gives every header through `withHeaders`, and that
// refuses a name that is no token and a value a client would read as more than one header. In http itself, where `httpRequest` and the functions that add a header are
// written, a request's `headers` must be written as `[]`, each header then given through
// `withHeader` or `withHeaders`. A header written into the list itself, a caller's agent with a
// line break in it among them, would reach the caller's client unread.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** The names of the properties only a request has together. */
const REQUEST = ['method', 'mostBytes'];

/** The package that makes a request and holds its headers to the rule. */
const MAKER = 'http';

/** What a package above {@link MAKER} makes a request with. */
const MADE_WITH = 'httpRequest';

/**
 * The place of each request written with headers of its own in `text`, the source of `file`, or,
 * where `file` is not in the package {@link MAKER}, of any request written as a value but what is
 * handed to {@link MADE_WITH}.
 */
export function unchecked(file: string, text: string): string[] {
    const found: string[] = [];
    const maker = file.startsWith(`${MAKER}/`);
    const root = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
    const named = (property: ts.ObjectLiteralElementLike, name: string): boolean =>
        property.name !== undefined &&
        ts.isIdentifier(property.name) &&
        property.name.text === name;
    // A literal whose parent is the call is one of its arguments, as the callee is a name.
    const handed = (node: ts.Node): boolean =>
        ts.isCallExpression(node.parent) &&
        ts.isIdentifier(node.parent.expression) &&
        node.parent.expression.text === MADE_WITH;
    const visit = (node: ts.Node): void => {
        if (
            ts.isObjectLiteralExpression(node) &&
            REQUEST.every((name) => node.properties.some((one) => named(one, name))) &&
            (maker || !handed(node))
        ) {
            const headers = node.properties.find((one) => named(one, 'headers'));
            const empty =
                headers !== undefined &&
                ts.isPropertyAssignment(headers) &&
                ts.isArrayLiteralExpression(headers.initializer) &&
                headers.initializer.elements.length === 0;
            if (!maker || !empty) {
                const { line } = root.getLineAndCharacterOfPosition(node.getStart());
                found.push(`${file}:${String(line + 1)}`);
            }
        }
        ts.forEachChild(node, visit);
    };
    visit(root);
    return found;
}

test('every request a package makes is made through http, its headers each given there', () => {
    const files = globSync('*/src/**/*.ts', { cwd: here });
    expect(files.length).toBeGreaterThan(100);
    const found = files.flatMap((file) => unchecked(file, readFileSync(join(here, file), 'utf8')));
    expect(found).toEqual([]);
});

test('a request with headers written into it is found, and one written as none only in http', () => {
    const made = [
        "const a = { method: 'GET', headers: [], mostBytes: 1 };",
        "const b = { method: 'GET', headers: [['User-Agent', agent]], mostBytes: 1 };",
        "const c = { method: 'GET', headers, mostBytes: 1 };",
        "const d = { method: 'GET', mostBytes: 1 };",
        "const e = { method: 'GET', headers: [['Accept', json]] };",
        'const f = { ...request, headers: [...request.headers, pair] };',
        "const g = httpRequest({ method: 'GET', headers: [['Accept', json]], mostBytes: 1 });",
        "const h = other({ method: 'GET', headers: [], mostBytes: 1 });",
        "const i = httpRequest(parts, { method: 'GET', mostBytes: 1 }.method);",
        "const j = new Failure('too_large', { mostBytes: 1 });",
    ].join('\n');
    // In http, what is handed to `httpRequest` is held to the rule too.
    expect(unchecked('http/src/made.ts', made)).toEqual([
        'http/src/made.ts:2',
        'http/src/made.ts:3',
        'http/src/made.ts:4',
        'http/src/made.ts:7',
        'http/src/made.ts:9',
    ]);
    // Above http, a request written as a value is found whatever its headers are, but where it is
    // what `httpRequest` is handed.
    const above = ['made.ts:1', 'made.ts:2', 'made.ts:3', 'made.ts:4', 'made.ts:8', 'made.ts:9'];
    expect(unchecked('mail/src/made.ts', made)).toEqual(above.map((at) => `mail/src/${at}`));
    expect(unchecked('httpx/src/made.ts', made)).toEqual(above.map((at) => `httpx/src/${at}`));
});
