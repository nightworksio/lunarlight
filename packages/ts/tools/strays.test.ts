// Every test that makes a replay ends it, as the arch rule over the Rust tests holds for the crates.
//
// cassette's `Replay` refuses a request it holds no answer to, and the code under test may well carry
// on after that: it tries again, falls back, or answers with an error the test does not look at.
// Only `finish()` says that a request strayed. So each function of a package's tests that makes one
// ends it with `finish()`, or builds it with `straysAnswered()`, which says that the test lets a
// stray be refused and looks at what comes of it. It is the one fake of the packages that is
// scripted and keeps what strayed; a `fetch` a test writes for itself fails as it is asked.
//
// Each file under a package's `test/` is read with the TypeScript compiler, and its functions are
// those of its own level: a declaration, a `const` set to a function, a method, and the function a
// call such as `test(…)` is handed. A closure is part of the function it is written in. A function
// makes a replay where it writes `new Replay(…)`, or calls a helper of its package's tests that
// hands one back: one whose return type names `Replay`. A helper is not held itself; what calls it
// is. A function ends what it makes where it calls `.finish()` or `.straysAnswered()`, or calls a
// function of its package's tests that does.
//
// A call is seen by its name, `helper(…)`, never as a method, and two functions of one name in one
// package's tests are taken for each other. Whatever `.finish()` is called on counts.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** The fake that refuses what it was not scripted to answer. */
const FAKE = 'Replay';

/** The calls that end it: the one that says what strayed, and the one that lets it. */
const ENDS: ReadonlySet<string> = new Set(['finish', 'straysAnswered']);

/** One function of a test file, as the check reads it. */
interface Read {
    readonly file: string;
    readonly line: number;
    /** Its name, or for the function a call is handed, the call's first argument. */
    readonly name: string;
    /** Whether its return type names the fake. */
    readonly handsOn: boolean;
    /** Whether it writes `new Replay(…)`. */
    readonly makes: boolean;
    /** Whether it calls `.finish()` or `.straysAnswered()`. */
    readonly ends: boolean;
    /** What it calls by name. */
    readonly calls: ReadonlySet<string>;
}

type Declared = ts.FunctionLikeDeclaration;

/** What `body`, a function's, makes, ends and calls, at every depth. */
function within(body: ts.Node): Pick<Read, 'makes' | 'ends' | 'calls'> {
    let [makes, ends] = [false, false];
    const calls = new Set<string>();
    const visit = (node: ts.Node): void => {
        if (
            ts.isNewExpression(node) &&
            ts.isIdentifier(node.expression) &&
            node.expression.text === FAKE
        ) {
            makes = true;
        }
        if (ts.isCallExpression(node)) {
            const callee = node.expression;
            if (ts.isPropertyAccessExpression(callee) && ENDS.has(callee.name.text)) {
                ends = true;
            } else if (ts.isIdentifier(callee)) {
                calls.add(callee.text);
            }
        }
        ts.forEachChild(node, visit);
    };
    visit(body);
    return { makes, ends, calls };
}

/** Each function of its own level that `text`, the file `file`, holds. */
export function functionsOf(file: string, text: string): Read[] {
    const tree = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
    const found: Read[] = [];
    const add = (name: string, node: Declared): void => {
        if (node.body === undefined) {
            return;
        }
        found.push({
            file,
            line: tree.getLineAndCharacterOfPosition(node.getStart(tree)).line + 1,
            name,
            handsOn: node.type?.getText(tree).includes(FAKE) ?? false,
            ...within(node.body),
        });
    };
    const visit = (node: ts.Node, named: string): void => {
        if (ts.isFunctionLike(node) && 'body' in node) {
            const own = node.name !== undefined && !ts.isComputedPropertyName(node.name);
            add(own ? node.name.getText(tree) : named, node);
            return;
        }
        if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name)) {
            const name = node.name.text;
            ts.forEachChild(node, (child) => {
                visit(child, name);
            });
            return;
        }
        if (ts.isCallExpression(node)) {
            const [first] = node.arguments;
            const title = first !== undefined && ts.isStringLiteralLike(first) ? first.text : named;
            ts.forEachChild(node, (child) => {
                visit(child, title);
            });
            return;
        }
        ts.forEachChild(node, (child) => {
            visit(child, named);
        });
    };
    visit(tree, '');
    return found;
}

/** The names of the functions that `kept` takes, and that are `seeded` or call one among them. */
function grown(
    functions: readonly Read[],
    seeded: (each: Read) => boolean,
    kept: (each: Read) => boolean,
): Set<string> {
    const names = new Set<string>();
    for (let before = -1; names.size !== before;) {
        before = names.size;
        for (const each of functions.filter(kept)) {
            if (seeded(each) || [...each.calls].some((call) => names.has(call))) {
                names.add(each.name);
            }
        }
    }
    return names;
}

/** Each function among `files`, a package's tests by path and text, that makes a replay and does not end it. */
export function unended(files: readonly (readonly [string, string])[]): string[] {
    const functions = files.flatMap(([file, text]) => functionsOf(file, text));
    const helpers = grown(
        functions,
        (each) => each.makes,
        (each) => each.handsOn,
    );
    const ending = grown(
        functions,
        (each) => each.ends,
        () => true,
    );
    const calling = (each: Read, names: Set<string>): boolean =>
        [...each.calls].some((call) => names.has(call));
    return functions
        .filter((each) => !each.handsOn && !each.ends)
        .filter((each) => each.makes || calling(each, helpers))
        .filter((each) => !calling(each, ending))
        .map(
            (each) =>
                `${each.file}:${String(each.line)}: '${each.name}' makes a replay and does not end it, so a request it refused passes unseen; call its finish(), or build it with straysAnswered() where the refusal is what the test looks at`,
        );
}

const PASSING = `
function replayed(name: string): Replay {
    return new Replay(cassette(name));
}

function ended(replay: Replay): void {
    replay.finish();
}

test('finished', async () => {
    const replay = new Replay(cassette('a'));
    await replay.fetch(URL);
    replay.finish();
});

test('refused on purpose', async () => {
    const replay = new Replay(cassette('a')).straysAnswered();
    await replay.fetch(URL);
});

test('through a helper, and ended by another', async () => {
    const replay = replayed('a');
    await replay.fetch(URL);
    ended(replay);
});

test('makes none', async () => {
    await scripted(answer('')).fetch(URL);
});
`;

const FAILING = `
const replayed = (name: string): Replay => new Replay(cassette(name));

test('unfinished', async () => {
    const replay = new Replay(cassette('a'));
    await replay.fetch(URL);
});

test('through a helper', async () => {
    await replayed('a').fetch(URL);
});

function played(): Promise<Response> {
    return new Replay(cassette('a')).fetch(URL);
}

class Flow {
    run(): void {
        new Replay(cassette('a')).repeating();
    }
}
`;

/** The names `unended` gives of `text`, as a test file of its own. */
const held = (text: string): string[] =>
    unended([['a/test/flows.test.ts', text]]).map(
        (sentence) => /'([^']*)'/.exec(sentence)?.[1] ?? sentence,
    );

test('a test that ends the replay it makes passes', () => {
    expect(held(PASSING)).toEqual([]);
});

test('a test that does not end the replay it makes is named', () => {
    expect(held(FAILING)).toEqual(['unfinished', 'through a helper', 'played', 'run']);
    expect(unended([['a/test/flows.test.ts', FAILING]])[0]).toBe(
        "a/test/flows.test.ts:4: 'unfinished' makes a replay and does not end it, so a request it refused passes unseen; call its finish(), or build it with straysAnswered() where the refusal is what the test looks at",
    );
});

test('a helper of another file of the tests is seen, and what only reads like a replay is not', () => {
    const helper = [
        'a/test/make.ts',
        'export const made = (): Replay => new Replay(empty);\n',
    ] as const;
    const uses = [
        'a/test/b.test.ts',
        "test('uses', async () => { await made().fetch(URL); });\n",
    ] as const;
    expect(unended([helper, uses])).toHaveLength(1);
    expect(unended([uses])).toEqual([]);
    const said =
        "// new Replay(cassette)\nconst said = 'new Replay(cassette)';\nconst kind: Replay = made;\n";
    expect(held(said)).toEqual([]);
});

test('every test of the packages ends the replay it makes', () => {
    const files = globSync(['*/test/**/*.ts', '*/src/**/*.test.ts'], { cwd: here });
    expect(files.length).toBeGreaterThan(50);
    const packages = new Set(files.map((path) => path.split('/')[0]));
    const found = [...packages].flatMap((name) =>
        unended(
            files
                .filter((path) => path.split('/')[0] === name)
                .map((path) => [path, readFileSync(join(here, path), 'utf8')] as const),
        ),
    );
    expect(found).toEqual([]);
});
