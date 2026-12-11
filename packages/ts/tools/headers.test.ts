// No package writes a header into a request it makes past http's check (AGENTS.md, rule 4: the
// Rust crate holds a request with a header that cannot be written as one that no client sends,
// and PHP's `Request` refuses it as it is made).
//
// A request is an object with a `mostBytes`, the bound only `HttpRequest` has. Every such object
// literal under a package's `src/` is read with the TypeScript compiler, and its `headers` must
// be written as `[]`: each header is then given through http's `withHeader` or `withHeaders`,
// which refuse a name that is no token and a value a client would read as more than one header.
// A header written into the list itself, a caller's agent with a line break in it among them,
// would reach the caller's client unread.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** The name of the property only a request has. */
const BOUND = 'mostBytes';

/** The place of each request written with headers of its own in `text`, the source of `file`. */
export function unchecked(file: string, text: string): string[] {
    const found: string[] = [];
    const root = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
    const named = (property: ts.ObjectLiteralElementLike, name: string): boolean =>
        property.name !== undefined &&
        ts.isIdentifier(property.name) &&
        property.name.text === name;
    const visit = (node: ts.Node): void => {
        if (
            ts.isObjectLiteralExpression(node) &&
            node.properties.some((one) => named(one, BOUND))
        ) {
            const headers = node.properties.find((one) => named(one, 'headers'));
            const empty =
                headers !== undefined &&
                ts.isPropertyAssignment(headers) &&
                ts.isArrayLiteralExpression(headers.initializer) &&
                headers.initializer.elements.length === 0;
            if (!empty) {
                const { line } = root.getLineAndCharacterOfPosition(node.getStart());
                found.push(`${file}:${String(line + 1)}`);
            }
        }
        ts.forEachChild(node, visit);
    };
    visit(root);
    return found;
}

test('every request a package makes is given its headers through withHeader', () => {
    const files = globSync('*/src/**/*.ts', { cwd: here });
    expect(files.length).toBeGreaterThan(100);
    const found = files.flatMap((file) => unchecked(file, readFileSync(join(here, file), 'utf8')));
    expect(found).toEqual([]);
});

test('a request with headers written into it is found, and one written as none is not', () => {
    const made = [
        "const a = { method: 'GET', headers: [], mostBytes: 1 };",
        "const b = { method: 'GET', headers: [['User-Agent', agent]], mostBytes: 1 };",
        "const c = { method: 'GET', headers, mostBytes: 1 };",
        "const d = { method: 'GET', mostBytes: 1 };",
        "const e = { method: 'GET', headers: [['Accept', json]] };",
        'const f = { ...request, headers: [...request.headers, pair] };',
    ].join('\n');
    expect(unchecked('made.ts', made)).toEqual(['made.ts:2', 'made.ts:3', 'made.ts:4']);
});
