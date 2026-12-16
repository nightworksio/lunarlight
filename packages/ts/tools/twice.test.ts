// No function is written twice, as the arch rule over the Rust sources holds for the crates.
//
// A helper written again in a second package is a second place to mend and a second answer to
// drift. So every function with a body under each package's `src/` and `test/`, and in the tools,
// is read with the TypeScript compiler: a function declaration, a method, a constructor and an
// accessor, and a `const` of a file's own level that is set to an arrow function or a function
// expression, which is how a module writes a function too. Its body is written in a normal form,
// and two functions in different files whose normal forms are the same fail, unless `twice.txt`
// beside this file holds them. A closure is part of the body it is written in, and is not
// compared alone.
//
// The normal form is the body's tokens, without comments, with each name the function binds, its
// parameters and its locals, written as the place it is first seen, the parameters first in their
// order: a copy whose locals are renamed is the same body. Every other name is kept, so is every
// literal, and statements are read in their order. A call of a function or a method of the same
// file, through its name or `this.`, is written as the callee's body: a helper of one file is often
// named as another's, `read` or `parse`, and does another thing. A constant of a file's own level
// is written as its value, so that two files that each read a table of their own the same way,
// `return WORDS[reason]`, are not one body.
//
// A body below `FLOOR` tokens is passed over, since a one-line accessor, constructor or fixture of
// a test is the same wherever it is written and says nothing. A helper, a function of a file's own
// level under a package's `src/`, is compared from `HELPER_FLOOR`: one line of it, as the host's
// source of random bytes is, is what another package would call, and a second copy of it is a
// second place to mend. Two functions of one file are passed over too: there the second sits beside
// the first.
//
// `twice.txt` is a list of groups, each opened by comment lines that say why its copies are there,
// and then one `file:name` a line; comment lines with no label after them say what the list is. A
// pair of copies that no group holds fails, and so does a line whose function is no longer the copy
// of another of its group, so the list only shrinks.
//
// A copy written in other words has a body of its own, which no normal form makes the first's: two
// readers of hexadecimal, one that tests for what is not a digit and one for a text of digits alone,
// each filling its bytes its own way, are one reader to their callers and two to the comparison. So
// the reading such a copy cannot help but write is looked for too: a byte read from two hexadecimal
// digits, `parseInt(text.slice(at, at + 2), 16)`, is written under a package's `src/` in bytes'
// `fromHex` alone, which reads hexadecimal as the crates' `base16ct` does, and every other package
// calls it. So is a count with the word for what it counts, `${n} ${n === 1 ? 'byte' : 'bytes'}`,
// which bytes' `numbered` alone writes, and a control character told as Unicode's `Cc`, by
// `\p{Cc}` or by the end of C1, `<= 0x9f`, which bytes' `isControl` alone tells.
import { createHash } from 'node:crypto';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

import { repository, source } from './files.ts';

const here = join(import.meta.dirname, '..');

/** The fewest tokens of a body, in its normal form, that are compared. */
const FLOOR = 20;

/** The fewest tokens of a helper's body, a function of a file's own level under `src/`, compared. */
const HELPER_FLOOR = 8;

/** The groups of copies known, each with why it is there. */
const KNOWN = 'packages/ts/tools/twice.txt';

/** One function, as the check compares it. */
interface Compared {
    /** How the list names it: `file:name`. */
    readonly label: string;
    readonly file: string;
    /** `name`, `Class.name`, or a second of one name in one file as `name#2`. */
    readonly name: string;
    readonly line: number;
    /** The body in its normal form. */
    readonly body: readonly string[];
    /** Whether it is a helper, a function of a file's own level under a package's `src/`. */
    readonly helper: boolean;
}

/** One group of the list: why its copies are there, and their labels. */
interface Known {
    readonly reason: string;
    readonly labels: readonly string[];
}

/** A function as it is found, before the calls of its file are marked. */
interface Found {
    readonly name: string;
    readonly line: number;
    readonly body: string[];
    /** Whether it is a method, which `this.` calls, and not a function of the file's own. */
    readonly method: boolean;
    /** Its name alone, as a call writes it. */
    readonly simple: string;
}

type Declared =
    | ts.FunctionDeclaration
    | ts.MethodDeclaration
    | ts.ConstructorDeclaration
    | ts.AccessorDeclaration
    | ts.ArrowFunction
    | ts.FunctionExpression;

/** Every function with a body that one file holds, read as the check compares it. */
function functionsOf(file: string, text: string): Compared[] {
    const tree = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
    const found: Found[] = [];
    const add = (name: string, simple: string, node: Declared, method: boolean): void => {
        if (node.body === undefined) {
            return;
        }
        const line = tree.getLineAndCharacterOfPosition(node.getStart(tree)).line + 1;
        found.push({ name, simple, line, body: normal(node, tree), method });
    };
    const visit = (node: ts.Node, owner: string | undefined): void => {
        if (ts.isFunctionDeclaration(node) && node.name !== undefined) {
            add(node.name.text, node.name.text, node, false);
        } else if (owner !== undefined && ts.isConstructorDeclaration(node)) {
            add(`${owner}.constructor`, 'constructor', node, true);
        } else if (
            owner !== undefined &&
            (ts.isMethodDeclaration(node) || ts.isAccessor(node)) &&
            !ts.isComputedPropertyName(node.name)
        ) {
            const prefix = ts.isGetAccessor(node) ? 'get ' : ts.isSetAccessor(node) ? 'set ' : '';
            add(
                `${owner}.${prefix}${node.name.getText(tree)}`,
                node.name.getText(tree),
                node,
                true,
            );
        }
        if (ts.isClassLike(node)) {
            const name = node.name?.text ?? 'class';
            node.members.forEach((member) => {
                visit(member, name);
            });
            return;
        }
        ts.forEachChild(node, (child) => {
            visit(child, undefined);
        });
    };
    const values = new Map<string, string>();
    for (const statement of tree.statements) {
        if (ts.isVariableStatement(statement)) {
            for (const declaration of statement.declarationList.declarations) {
                const set = declaration.initializer;
                if (!ts.isIdentifier(declaration.name) || set === undefined) {
                    continue;
                }
                if (ts.isArrowFunction(set) || ts.isFunctionExpression(set)) {
                    add(declaration.name.text, declaration.name.text, set, false);
                } else {
                    values.set(
                        declaration.name.text,
                        mark([tokensOf(set, tree).map((token) => token.getText(tree))]),
                    );
                }
            }
        }
        visit(statement, undefined);
    }
    const marks = (method: boolean): Map<string, string> => {
        const bodies = new Map<string, string[][]>();
        for (const each of found.filter((one) => one.method === method)) {
            bodies.set(each.simple, [...(bodies.get(each.simple) ?? []), each.body]);
        }
        return new Map([...bodies].map(([name, all]) => [name, mark(all)]));
    };
    const [free, methods] = [marks(false), marks(true)];
    const seen = new Map<string, number>();
    return found.map((each) => {
        const count = (seen.get(each.name) ?? 0) + 1;
        seen.set(each.name, count);
        const name = count > 1 ? `${each.name}#${String(count)}` : each.name;
        return {
            label: `${file}:${name}`,
            file,
            name,
            line: each.line,
            body: resolved(each.body, free, methods, values),
            helper: !each.method && /(?:^|\/)[^/]+\/src\//.test(file),
        };
    });
}

/** The names a function binds: its parameters', its locals', and those of the closures in it. */
function bound(node: Declared): Set<string> {
    const names = new Set<string>();
    const take = (name: ts.BindingName): void => {
        if (ts.isIdentifier(name)) {
            names.add(name.text);
        } else {
            for (const element of name.elements) {
                if (!ts.isOmittedExpression(element)) {
                    take(element.name);
                }
            }
        }
    };
    const visit = (child: ts.Node): void => {
        if (ts.isParameter(child) || ts.isVariableDeclaration(child)) {
            take(child.name);
        } else if (ts.isFunctionDeclaration(child) && child.name !== undefined) {
            names.add(child.name.text);
        }
        ts.forEachChild(child, visit);
    };
    node.parameters.forEach(visit);
    if (node.body !== undefined) {
        visit(node.body);
    }
    return names;
}

/** Whether an identifier names a member, as `a.name`, `{ name: a }` and `name() {}` do. */
function member(identifier: ts.Node): boolean {
    const parent = identifier.parent;
    return (
        (ts.isPropertyAccessExpression(parent) && parent.name === identifier) ||
        ((ts.isPropertyAssignment(parent) ||
            ts.isMethodDeclaration(parent) ||
            ts.isPropertyDeclaration(parent) ||
            ts.isPropertySignature(parent) ||
            ts.isAccessor(parent)) &&
            parent.name === identifier)
    );
}

/**
 * A body in its normal form: its tokens as text, without comments, and each name it binds as the
 * place it was first seen, the parameters' first, in their order.
 */
function normal(node: Declared, tree: ts.SourceFile): string[] {
    const names = bound(node);
    const places = new Map<string, number>();
    const place = (name: string): string => {
        if (!places.has(name)) {
            places.set(name, places.size);
        }
        return `$${String(places.get(name))}`;
    };
    const order = (child: ts.Node): void => {
        if (ts.isParameter(child) || ts.isBindingElement(child)) {
            order(child.name);
        } else if (ts.isIdentifier(child)) {
            place(child.text);
        } else {
            ts.forEachChild(child, order);
        }
    };
    node.parameters.forEach((parameter) => {
        order(parameter.name);
    });
    return node.body === undefined
        ? []
        : tokensOf(node.body, tree).map((token) =>
              ts.isIdentifier(token) && names.has(token.text) && !member(token)
                  ? place(token.text)
                  : token.getText(tree),
          );
}

/** A short mark of what `parts` are, which two of the same parts share. */
function mark(parts: readonly (readonly string[])[]): string {
    return createHash('sha256').update(JSON.stringify(parts)).digest('hex').slice(0, 16);
}

/** The tokens of `node`, in their order, without comments. */
function tokensOf(node: ts.Node, tree: ts.SourceFile): ts.Node[] {
    const found: ts.Node[] = [];
    const leaves = (child: ts.Node): void => {
        if (ts.isJSDoc(child)) {
            return;
        }
        const children = child.getChildren(tree);
        if (children.length > 0) {
            children.forEach(leaves);
        } else if (child.getWidth(tree) > 0) {
            found.push(child);
        }
    };
    leaves(node);
    return found;
}

/**
 * A body with each call of a function or a method of its own file written as the callee's mark,
 * and each constant of its file's own level as the mark of its value: each file's own table read
 * the same way is not one body.
 */
function resolved(
    body: readonly string[],
    free: ReadonlyMap<string, string>,
    methods: ReadonlyMap<string, string>,
    values: ReadonlyMap<string, string>,
): string[] {
    return body.map((token, at) => {
        const [before, owner] = [body[at - 1] ?? '', body[at - 2] ?? ''];
        if (body[at + 1] !== '(') {
            const value = before === '.' || before === '?.' ? undefined : values.get(token);
            return value === undefined ? token : `${token}@${value}`;
        }
        const mark =
            before === '.' || before === '?.'
                ? owner === 'this'
                    ? methods.get(token)
                    : undefined
                : before === 'function' || before === 'new'
                  ? undefined
                  : free.get(token);
        return mark === undefined ? token : `${token}@${mark}`;
    });
}

/**
 * Every set of functions in more than one file with one body of at least `FLOOR` tokens, or
 * `HELPER_FLOOR` of a helper, each set in the order of its labels, and the sets in the order of
 * their first.
 */
function copies(functions: readonly Compared[]): Compared[][] {
    const byBody = new Map<string, Compared[]>();
    for (const each of functions.filter(
        (one) => one.body.length >= (one.helper ? HELPER_FLOOR : FLOOR),
    )) {
        const key = each.body.join('\0');
        byBody.set(key, [...(byBody.get(key) ?? []), each]);
    }
    const order = (a: Compared, b: Compared) => (a.label < b.label ? -1 : 1);
    return [...byBody.values()]
        .filter((set) => new Set(set.map((each) => each.file)).size > 1)
        .map((set) => [...set].sort(order))
        .sort((a, b) => ((a[0]?.label ?? '') < (b[0]?.label ?? '') ? -1 : 1));
}

/** The groups of the list of known copies, and a sentence for what in it is not a group. */
function known(text: string): { groups: Known[]; wrong: string[] } {
    const groups: Known[] = [];
    const wrong: string[] = [];
    let current: { reason: string; labels: string[]; line: number } | undefined;
    const close = (): void => {
        // Comment lines alone say what the list is, and hold no group.
        if (current === undefined || current.labels.length === 0) {
            current = undefined;
            return;
        }
        if (current.reason === '') {
            wrong.push(
                `line ${String(current.line)}: a group of known copies says why they are there in a \`#\` line above it`,
            );
        } else if (current.labels.length < 2) {
            wrong.push(
                `line ${String(current.line)}: a group of known copies names at least two functions`,
            );
        } else {
            groups.push({ reason: current.reason, labels: current.labels });
        }
        current = undefined;
    };
    text.split('\n').forEach((raw, index) => {
        const line = raw.trim();
        if (line === '') {
            close();
            return;
        }
        current ??= { reason: '', labels: [], line: index + 1 };
        if (line.startsWith('#') && current.labels.length === 0) {
            current.reason = `${current.reason} ${line.slice(1).trim()}`.trim();
        } else if (line.startsWith('#')) {
            wrong.push(`line ${String(index + 1)}: a group's reason is written above its labels`);
        } else {
            current.labels.push(line);
        }
    });
    close();
    return { groups, wrong };
}

/**
 * What the copies found and the known groups disagree on, a sentence each: a pair of copies in two
 * files that no group holds, and a label of a group whose function is the copy of no other
 * function of its group.
 */
function compare(found: readonly Compared[][], groups: readonly Known[]): string[] {
    const groupOf = new Map<string, number>();
    groups.forEach((group, index) => {
        group.labels.forEach((label) => groupOf.set(label, index));
    });
    const sentences: string[] = [];
    const paired = new Set<string>();
    for (const set of found) {
        set.forEach((a, first) => {
            for (const b of set.slice(first + 1)) {
                if (a.file === b.file) {
                    continue;
                }
                const held = groupOf.has(a.label) && groupOf.get(a.label) === groupOf.get(b.label);
                if (held) {
                    paired.add(a.label).add(b.label);
                } else {
                    sentences.push(
                        `${a.file}:${String(a.line)}: \`${a.name}\` is written again at ${b.file}:${String(b.line)} as \`${b.name}\`; call one from the other, or move it to a package at or below both (SPEC 2.2) and call it from each`,
                    );
                }
            }
        });
    }
    for (const group of groups) {
        for (const label of group.labels.filter((each) => !paired.has(each))) {
            sentences.push(
                `the known copy ${label} is not the copy of another of its group any more; take its line out of the list`,
            );
        }
    }
    return sentences;
}

/** The one function under the packages' `src/` that reads a byte from two hexadecimal digits. */
const HEX_READER = 'packages/ts/bytes/src/hex.ts:fromHex';

/**
 * The functions that read a byte from two hexadecimal digits and are no reader of hexadecimal, each
 * with why it reads its own.
 */
const HEX_SEARCHES: Readonly<Record<string, string>> = {
    'packages/ts/redact/src/layers.ts:fromHex':
        'it looks through a text for a secret written in it, as the crate does: every run of digits, from its first digit or its second, keeping the whole pairs a reader refuses as an odd digit',
};

/**
 * Each function of `text` that writes what `writes` looks for, by its `file:name`: the function, the
 * method or the `const` it is written in, the innermost that has a name.
 */
function writing(
    file: string,
    text: string,
    writes: (node: ts.Node, tree: ts.SourceFile) => boolean,
): string[] {
    const tree = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
    const found: string[] = [];
    const visit = (node: ts.Node, owner: string): void => {
        let named = owner;
        if (
            ((ts.isFunctionDeclaration(node) || ts.isMethodDeclaration(node)) &&
                node.name !== undefined) ||
            ts.isVariableDeclaration(node)
        ) {
            named = node.name?.getText(tree) ?? owner;
        } else if (ts.isConstructorDeclaration(node)) {
            named = 'constructor';
        }
        if (writes(node, tree)) {
            found.push(`${file}:${named}`);
        }
        ts.forEachChild(node, (child) => {
            visit(child, named);
        });
    };
    visit(tree, '');
    return found;
}

/**
 * Each function of `text` that reads a byte from two hexadecimal digits, as
 * `parseInt(text.slice(at, at + 2), 16)` does, by its `file:name`.
 */
function hexReads(file: string, text: string): string[] {
    return writing(file, text, readsAByte);
}

/** Whether `node` is `parseInt(text.slice(at, at + 2), 16)`, written with any names. */
function readsAByte(node: ts.Node, tree: ts.SourceFile): boolean {
    if (
        !ts.isCallExpression(node) ||
        !/^(?:Number\.)?parseInt$/.test(node.expression.getText(tree))
    ) {
        return false;
    }
    const [digits, radix] = node.arguments;
    if (radix?.getText(tree) !== '16' || digits === undefined || !ts.isCallExpression(digits)) {
        return false;
    }
    const [from, to] = digits.arguments;
    return (
        ts.isPropertyAccessExpression(digits.expression) &&
        digits.expression.name.text === 'slice' &&
        from !== undefined &&
        to !== undefined &&
        ts.isBinaryExpression(to) &&
        to.operatorToken.kind === ts.SyntaxKind.PlusToken &&
        to.left.getText(tree) === from.getText(tree) &&
        to.right.getText(tree) === '2'
    );
}

/** What `find` finds in every file under a package's `src/`, by `file:name`. */
function underSources(find: (file: string, text: string) => string[]): string[] {
    return globSync('*/src/**/*.ts', { cwd: here })
        .sort()
        .flatMap((path) =>
            find(
                join(here, path).slice(repository.length + 1),
                readFileSync(join(here, path), 'utf8'),
            ),
        );
}

test('a byte is read from two hexadecimal digits by bytes alone', () => {
    const reads = underSources(hexReads);
    expect(reads).toContain(HEX_READER);
    expect(
        reads.filter((label) => label !== HEX_READER && !(label in HEX_SEARCHES)),
        `read hexadecimal with \`fromHex\` of @nightworksio/lunarlight-bytes`,
    ).toEqual([]);
    expect(
        Object.keys(HEX_SEARCHES).filter((label) => !reads.includes(label)),
        'a search that reads no hexadecimal any more is taken out of HEX_SEARCHES',
    ).toEqual([]);
});

test.each([
    [
        'a byte by its place',
        'function a(t: string) { return Uint8Array.from({ length: 2 }, (_, i) => Number.parseInt(t.slice(2 * i, 2 * i + 2), 16)); }',
        ['one.ts:a'],
    ],
    [
        'a byte by its digit, in a loop',
        'const b = (t: string) => { for (let i = 0; i + 2 <= t.length; i += 2) { parseInt(t.slice(i, i + 2), 16); } };',
        ['one.ts:b'],
    ],
    [
        'a method',
        'class C { d(t: string) { return parseInt(t.slice(0, 0 + 2), 16); } }',
        ['one.ts:d'],
    ],
    ['a pair read whole', 'function e(pair: string) { return Number.parseInt(pair, 16); }', []],
    [
        'a word of eight digits',
        'function f(t: string, i: number) { return Number.parseInt(t.slice(8 * i, 8 * i + 8), 16); }',
        [],
    ],
    [
        'a decimal pair',
        'function g(t: string, i: number) { return Number.parseInt(t.slice(i, i + 2), 10); }',
        [],
    ],
    [
        'a pair that does not begin where it is cut',
        'function h(t: string, i: number) { return Number.parseInt(t.slice(i, 1 + 2), 16); }',
        [],
    ],
    [
        'a slice past it',
        'function k(t: string, i: number) { return Number.parseInt(t.slice(i), 16) + t.slice(i, i + 2).length; }',
        [],
    ],
    [
        'another call',
        'function m(t: string, i: number) { return Number.parseFloat(t.slice(i, i + 2)) + parseInt(cut(t, i, i + 2), 16); }',
        [],
    ],
    [
        'another sum',
        'function n(t: string, i: number) { return parseInt(t.slice(i, i - 2), 16) + parseInt(t.slice(i, i + 3), 16); }',
        [],
    ],
] as const)('%s: a byte read from two hexadecimal digits is found', (_, text, found) => {
    expect(hexReads('one.ts', text)).toEqual(found);
});

/** The one function under the packages' `src/` that writes a count with its word. */
const COUNT_WRITER = 'packages/ts/bytes/src/bounds.ts:numbered';

/**
 * Whether `node` is a template that writes a count and then its word, `${n} ${n === 1 ? a : b}`,
 * or with `String(n)`, written with any names.
 */
function countsInWords(node: ts.Node, tree: ts.SourceFile): boolean {
    if (!ts.isTemplateExpression(node)) {
        return false;
    }
    return node.templateSpans.some((span, at) => {
        const word = span.expression;
        const before = node.templateSpans[at - 1];
        if (
            before?.literal.text !== ' ' ||
            !ts.isConditionalExpression(word) ||
            !ts.isBinaryExpression(word.condition) ||
            word.condition.operatorToken.kind !== ts.SyntaxKind.EqualsEqualsEqualsToken ||
            word.condition.right.getText(tree) !== '1'
        ) {
            return false;
        }
        const count = word.condition.left.getText(tree);
        return [count, `String(${count})`].includes(before.expression.getText(tree));
    });
}

/** Each function of `text` that writes a count with its word by hand, by its `file:name`. */
function countWords(file: string, text: string): string[] {
    return writing(file, text, countsInWords);
}

test('a count is written with its word by bytes alone', () => {
    const writes = underSources(countWords);
    expect(writes).toContain(COUNT_WRITER);
    expect(
        writes.filter((label) => label !== COUNT_WRITER),
        'write a count with its word with `numbered` of @nightworksio/lunarlight-bytes',
    ).toEqual([]);
});

test.each([
    ['a count', 'const a = (n: number) => `${n} ${n === 1 ? "byte" : "bytes"}`;', ['one.ts:a']],
    [
        'a count written as a string, in a sentence',
        'function b(n: number) { return `at most ${String(n)} ${n === 1 ? one : many} are read`; }',
        ['one.ts:b'],
    ],
    [
        'a method',
        'class C { d(o: { n: number }) { return `${o.n} ${o.n === 1 ? "line" : "lines"}`; } }',
        ['one.ts:d'],
    ],
    [
        'a constructor',
        'class D { constructor(n: number) { this.s = `${n} ${n === 1 ? "is" : "are"}`; } }',
        ['one.ts:constructor'],
    ],
    ['a word alone', 'function e(n: number) { return `${n === 1 ? "is" : "are"}`; }', []],
    [
        'a word apart from its count',
        'function f(n: number) { return `${n} more ${n === 1 ? "byte" : "bytes"}`; }',
        [],
    ],
    [
        'the word of another count',
        'function g(n: number, m: number) { return `${n} ${m === 1 ? "byte" : "bytes"}`; }',
        [],
    ],
    [
        'another test',
        'function h(n: number) { return `${n} ${n === 2 ? "pair" : "bytes"}` + `${n} ${n > 1 ? "a" : "b"}`; }',
        [],
    ],
] as const)('%s: a count with its word is found', (_, text, found) => {
    expect(countWords('one.ts', text)).toEqual(found);
});

/** The one function under the packages' `src/` that tells a control character. */
const CONTROL_TELLER = 'packages/ts/bytes/src/text.ts:isControl';

/**
 * The functions that name Unicode's `Cc` or the end of C1 and tell no control character as
 * `isControl` does, each with why it writes its own.
 */
const CONTROL_OTHERS: Readonly<Record<string, string>> = {
    'packages/ts/bytes/src/text.ts:ESCAPED':
        "it is the set Rust's `escape_debug` escapes, of which `Cc` is one category among several, read in one pattern over a text",
    'packages/ts/jsonld/src/html/decode.ts:character':
        'it is the range of a numeric reference that HTML reads as Windows-1252, which is no question of a control',
    'packages/ts/yaml/src/spell.ts:escaped':
        "it chooses YAML's `\\x` escape of two digits, which reaches U+009F, over `\\u` of four",
};

/**
 * Whether `node` tells a control character as Unicode's `Cc` by hand: a pattern that names `Cc`, or
 * a comparison with the end of C1, U+009F.
 */
function tellsControls(node: ts.Node, tree: ts.SourceFile): boolean {
    if (ts.isRegularExpressionLiteral(node)) {
        return /\\p\{(?:Cc|Control|gc=Cc|General_Category=Cc)\}/u.test(node.text);
    }
    if (!ts.isBinaryExpression(node) || !ts.isNumericLiteral(node.right)) {
        return false;
    }
    const bound = Number(node.right.getText(tree).replaceAll('_', ''));
    const operator = node.operatorToken.kind;
    return (
        (operator === ts.SyntaxKind.LessThanEqualsToken && bound === 0x9f) ||
        (operator === ts.SyntaxKind.LessThanToken && bound === 0xa0)
    );
}

/** Each function of `text` that tells a control character by hand, by its `file:name`. */
function controlTells(file: string, text: string): string[] {
    return writing(file, text, tellsControls);
}

test('a control character is told by bytes alone', () => {
    const tells = underSources(controlTells);
    expect(tells).toContain(CONTROL_TELLER);
    expect(
        tells.filter((label) => label !== CONTROL_TELLER && !(label in CONTROL_OTHERS)),
        'tell a control character with `isControl` or `holdsControl` of @nightworksio/lunarlight-bytes',
    ).toEqual([]);
    expect(
        Object.keys(CONTROL_OTHERS).filter((label) => !tells.includes(label)),
        'a function that names Cc or C1 no more is taken out of CONTROL_OTHERS',
    ).toEqual([]);
});

test.each([
    ['a pattern', 'const a = (t: string) => /\\p{Cc}/u.test(t);', ['one.ts:a']],
    [
        'a pattern in a class',
        'function b(t: string) { return /[;\\p{Cc}]/u.test(t); }',
        ['one.ts:b'],
    ],
    ['a pattern by its long name', 'const c = /\\p{Control}/u;', ['one.ts:c']],
    [
        'the ranges by hand',
        'class C { d(p: number) { return p <= 0x1f || (p >= 0x7f && p <= 0x9f); } }',
        ['one.ts:d'],
    ],
    ['short of the end', 'function e(p: number) { return p < 0xa0; }', ['one.ts:e']],
    ['C0 alone', 'function f(p: number) { return p < 0x20 || p === 0x7f; }', []],
    ['another category', 'const g = /\\p{Cf}/u;', []],
    ['another bound', 'function h(p: number) { return p <= 0x9e || p >= 0x9f; }', []],
] as const)('%s: a control told by hand is found', (_, text, found) => {
    expect(controlTells('one.ts', text)).toEqual(found);
});

test('no function is written twice but those the list holds', () => {
    const list = known(source(KNOWN));
    expect(list.wrong, 'write each group of twice.txt as its comment says').toEqual([]);
    const functions = globSync(['*/src/**/*.ts', '*/test/**/*.ts', 'tools/*.ts'], { cwd: here })
        .sort()
        .flatMap((path) =>
            functionsOf(
                join(here, path).slice(repository.length + 1),
                readFileSync(join(here, path), 'utf8'),
            ),
        );
    expect(functions.length).toBeGreaterThan(1000);
    expect(compare(copies(functions), list.groups)).toEqual([]);
});

const SUM =
    'function %s(items: number[]): number { let total = 0; for (const item of items) { total += item * 2; } return total; }';

test.each([
    [
        'a copy with its locals renamed',
        SUM.replace('%s', 'first'),
        'function second(values: number[]): number { let sum = 0; for (const value of values) { sum += value * 2; } return sum; }',
        ['one.ts:first ~ other.ts:second'],
    ],
    [
        'the same body under another name',
        SUM.replace('%s', 'first'),
        SUM.replace('%s', 'second'),
        ['one.ts:first ~ other.ts:second'],
    ],
    [
        'a function written as a constant',
        SUM.replace('%s', 'first'),
        'export const second = (values: number[]): number => { let sum = 0; for (const value of values) { sum += value * 2; } return sum; };',
        ['one.ts:first ~ other.ts:second'],
    ],
    [
        'the same statements in another order',
        'function first(a: number[]): number[] { const b = a.length; const c = Math.max(...a); const d = Math.min(...a); return [b, c, d]; }',
        'function second(a: number[]): number[] { const c = Math.max(...a); const b = a.length; const d = Math.min(...a); return [b, c, d]; }',
        [],
    ],
    [
        'another literal',
        SUM.replace('%s', 'first'),
        SUM.replace('%s', 'second').replace('* 2', '* 3'),
        [],
    ],
    [
        'one name, another body',
        SUM.replace('%s', 'first'),
        'function first(items: number[]): number { let total = 1; for (const item of items) { total *= item + 2; } return total; }',
        [],
    ],
    [
        'the parameters swapped',
        'function first(a: number, b: number): number { return Math.floor(a / b) + Math.floor(a / 2) + Math.floor(b / 3); }',
        'function second(a: number, b: number): number { return Math.floor(b / a) + Math.floor(b / 2) + Math.floor(a / 3); }',
        [],
    ],
    [
        'a one-liner under the floor',
        'class A { readonly #all: number[] = []; count(): number { return this.#all.length; } }',
        'class B { readonly #all: number[] = []; count(): number { return this.#all.length; } }',
        [],
    ],
    [
        'methods of two classes, and a field named as a local',
        "class A { shown(a: string[]): string { return a.map((b) => `'${b}'`).join(', ').concat(a.length.toString()); } }",
        "class B { quoted(x: string[]): string { return x.map((y) => `'${y}'`).join(', ').concat(x.length.toString()); } }",
        ['one.ts:A.shown ~ other.ts:B.quoted'],
    ],
    [
        'helpers of their own, called alike',
        "function read(a: string): string[] { return a.split(','); }\nfunction first(a: string[]): number { const b = read(a[0] ?? ''); const c = read(a[1] ?? ''); return b.length + c.length; }",
        "function read(a: string): string[] { return [...a]; }\nfunction first(a: string[]): number { const b = read(a[0] ?? ''); const c = read(a[1] ?? ''); return b.length + c.length; }",
        [],
    ],
    [
        'copies of one helper, called alike',
        "function read(a: string): string[] { return a.split(','); }\nfunction first(a: string[]): number { const b = read(a[0] ?? ''); const c = read(a[1] ?? ''); return b.length + c.length; }",
        "function read(a: string): string[] { return a.split(','); }\nfunction first(a: string[]): number { const b = read(a[0] ?? ''); const c = read(a[1] ?? ''); return b.length + c.length; }",
        ['one.ts:first ~ other.ts:first'],
    ],
] as const)(
    '%s: two functions are copies when their bodies are one body',
    (_, one, other, found) => {
        const pairs = copies([
            ...functionsOf('one.ts', one),
            ...functionsOf('other.ts', other),
        ]).map((set) => set.map((each) => each.label).join(' ~ '));
        expect(pairs).toEqual(found);
    },
);

const HOST = 'export const HOST = (bytes: Uint8Array): void => { crypto.getRandomValues(bytes); };';

const SAYS = (word: string) =>
    `const WORDS = { a: '${word}' } as const;\nexport function says(reason: 'a'): string { return WORDS[reason]; }`;

test.each([
    [
        'a helper of two packages, below the floor',
        'a/src/one.ts',
        HOST,
        'b/src/other.ts',
        HOST,
        true,
    ],
    [
        'a fixture of two tests, below the floor',
        'a/test/one.ts',
        HOST,
        'b/test/other.ts',
        HOST,
        false,
    ],
    [
        'a helper and a fixture, below the floor',
        'a/src/one.ts',
        HOST,
        'b/test/other.ts',
        HOST,
        false,
    ],
    [
        "each file's own table, read alike",
        'a/src/one.ts',
        SAYS('x'),
        'b/src/other.ts',
        SAYS('y'),
        false,
    ],
    [
        'one table in two files, read alike',
        'a/src/one.ts',
        SAYS('x'),
        'b/src/other.ts',
        SAYS('x'),
        true,
    ],
] as const)(
    '%s: a short body is compared where it is a helper',
    (_, first, one, second, other, paired) => {
        const found = copies([...functionsOf(first, one), ...functionsOf(second, other)]);
        expect(found).toHaveLength(paired ? 1 : 0);
    },
);

test('two functions of one file are not a pair', () => {
    expect(
        copies(functionsOf('one.ts', `${SUM.replace('%s', 'a')}\n${SUM.replace('%s', 'b')}`)),
    ).toEqual([]);
});

test('a function is named by its class, and a second of one name by its place', () => {
    const text = [
        'export function free(): number { return 1; }',
        'class B { constructor() {} c(): void {} get d(): number { return 1; } abstract e(): void; }',
        'namespace F { export function free(): number { return 2; } }',
        'const g = new (class { h(): void {} })();',
        'declare function i(): void;',
    ].join('\n');
    expect(functionsOf('f.ts', text).map((each) => each.label)).toEqual([
        'f.ts:free',
        'f.ts:B.constructor',
        'f.ts:B.c',
        'f.ts:B.get d',
        'f.ts:free#2',
        'f.ts:class.h',
    ]);
});

test.each([
    [
        'groups with reasons',
        '# Q1: one.\n# More of it.\na.ts:x\nb.ts:y\n\n# Q2\nc.ts:z\nd.ts:w\n',
        [
            { reason: 'Q1: one. More of it.', labels: ['a.ts:x', 'b.ts:y'] },
            { reason: 'Q2', labels: ['c.ts:z', 'd.ts:w'] },
        ],
        [],
    ],
    ['nothing', '', [], []],
    ['comment lines alone', '# What the list is.\n\n', [], []],
    [
        'a group without a reason',
        'a.ts:x\nb.ts:y\n',
        [],
        ['line 1: a group of known copies says why they are there in a `#` line above it'],
    ],
    [
        'a group of one',
        '# Q1\na.ts:x\n',
        [],
        ['line 1: a group of known copies names at least two functions'],
    ],
    [
        'a reason among the labels',
        '# Q1\na.ts:x\n# more\nb.ts:y\n',
        [{ reason: 'Q1', labels: ['a.ts:x', 'b.ts:y'] }],
        ["line 3: a group's reason is written above its labels"],
    ],
] as const)('%s: the list is read as groups, each with its reason', (_, text, groups, wrong) => {
    expect(known(text)).toEqual({ groups, wrong });
});

test('a pair the list does not hold fails, and so does a line that is no copy any more', () => {
    const functions = ['a', 'b', 'c'].flatMap((name) =>
        functionsOf(`${name}.ts`, `\n${SUM.replace('%s', name)}`),
    );
    const found = copies(functions);
    expect(compare(found, known('# Q1\na.ts:a\nb.ts:b\nc.ts:c\n').groups)).toEqual([]);
    expect(compare(found, known('# Q1\na.ts:a\nb.ts:b\nd.ts:d\n').groups)).toEqual([
        'a.ts:2: `a` is written again at c.ts:2 as `c`; call one from the other, or move it to a package at or below both (SPEC 2.2) and call it from each',
        'b.ts:2: `b` is written again at c.ts:2 as `c`; call one from the other, or move it to a package at or below both (SPEC 2.2) and call it from each',
        'the known copy d.ts:d is not the copy of another of its group any more; take its line out of the list',
    ]);
});
