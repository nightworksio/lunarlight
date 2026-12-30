// Nothing a package holds can print a secret (AGENTS.md, rule 3), as its source says.
//
// Every class, interface and type under a package's `src/` is read with the TypeScript compiler,
// and each property is judged by its name and its type: a class's property, a parameter that is
// one, and the property of an interface or of an object type wherever it is written. A property
// whose name holds the words of a line of the arch rule's list holds what it is named for in the
// `secret` package's `Secret`, `SecretText` or `SecretBytes`, whose string, JSON and inspection
// are a redaction.
// A class with such a property, or a private field named for one, says how it is shown, by a
// `toJSON` and by the hook Node's inspector asks for, so that what it holds next to the credential
// is never printed with it.
//
// Five things tell apart a name that only sounds like a credential's:
//
// - it names a member of an object type written as a parameter's type, which is a parameter, and a
//   parameter is not judged, as a function's own are not: what it is handed it does not hold;
// - it names a member of the type a `toJSON` answers, which is what a class shows in its stead;
// - it is a private field, `#token`, which nothing that walks an object's properties reaches, the
//   way `Secret` holds its own value; its class still says how it is shown;
// - its type cannot hold text a caller handed over: a number, a truth value, a literal written in
//   the source, a function, or a type of a package here, which is judged where it is declared, as
//   a lexer's `Token` is;
// - a container's type is what it holds, as `readonly Token[]` says.
//
// A name whose credential's words are followed by a word of a line of the list that starts with
// `-`, `name` or `type`, says what one is called or of what kind, as `secretName` and `tokenType`
// do, and not what it is, and holds none: the list says so, and the Rust rule reads it alike.
//
// The Rust rule needs none of these, since a type there escapes it by writing its own `Debug`,
// and a TypeScript object has every property it holds printed unless it says otherwise.
import { globSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

import { repository, source } from './files.ts';

const here = join(import.meta.dirname, '..');

/** The words that name a credential, which the arch rule over the Rust sources reads too. */
const WORDS = 'crates/lunarlight-arch/credentials.txt';

/** The types of the `secret` package whose every showing is a redaction. */
const REDACTING = ['Secret', 'SecretText', 'SecretBytes'];

/** The kinds of type that hold no text a caller could hand over. */
const TEXTLESS =
    ts.TypeFlags.NumberLike |
    ts.TypeFlags.BooleanLike |
    ts.TypeFlags.BigIntLike |
    ts.TypeFlags.EnumLike |
    ts.TypeFlags.StringLiteral |
    ts.TypeFlags.ESSymbolLike |
    ts.TypeFlags.Undefined |
    ts.TypeFlags.Null |
    ts.TypeFlags.Void |
    ts.TypeFlags.Never;

/** The key Node's inspector looks a class's own showing up by. */
const INSPECTOR = 'nodejs.util.inspect.custom';

/**
 * What one reading found: each property named for a credential held bare, and each class that holds
 * one and does not say how it is shown, each written as its place and what is there.
 */
interface Judged {
    readonly bare: string[];
    readonly unredacted: string[];
}

/** The lines of the list of words, each as its words. */
const lines: readonly (readonly string[])[] = source(WORDS)
    .split('\n')
    .map((line) => line.trim().split(/\s+/).filter(Boolean))
    .filter((cut) => cut.length > 0);

/** The lines of the list, but for a comment and a line that starts with `-`, which `ABOUT` reads. */
const entries = lines.filter(([first = '']) => !first.startsWith('#') && !first.startsWith('-'));

/**
 * The words of the list that, straight after a line's words, make a name say what a credential is
 * called or of what kind: each line that starts with `-`, without it.
 */
export const ABOUT: readonly string[] = source(WORDS)
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line.startsWith('-'))
    .map((line) => line.slice(1).trim())
    .filter(Boolean);

/**
 * The words of a name, in lower case, as the arch rule cuts it: at each `_`, and where a capital
 * starts after a small letter or a digit, or before a small letter after a capital.
 */
export function words(name: string): string[] {
    const upper = (c: string) => c !== c.toLowerCase();
    const lower = (c: string) => c !== c.toUpperCase();
    const found: string[] = [];
    let word = '';
    for (let at = 0; at < name.length; at += 1) {
        const [before, letter, after] = [name.charAt(at - 1), name.charAt(at), name.charAt(at + 1)];
        const starts =
            upper(letter) &&
            (lower(before) || /^[0-9]$/.test(before) || (upper(before) && lower(after)));
        if (letter === '_' || starts) {
            found.push(word);
            word = '';
        }
        if (letter !== '_') {
            word += letter.toLowerCase();
        }
    }
    return [...found, word].filter((each) => each !== '');
}

/**
 * Whether `name` may hold a credential: its words hold the words of a line of the list, in a row,
 * and no word after them makes it say what the credential is called or of what kind.
 */
export function isCredential(name: string): boolean {
    const cut = words(name);
    return entries.some((entry) =>
        cut.some(
            (_, at) =>
                entry.every((word, offset) => cut[at + offset] === word) &&
                !ABOUT.includes(cut[at + entry.length] ?? ''),
        ),
    );
}

/** The options every package is checked with, as `tsconfig.json` gives them. */
function options(): ts.CompilerOptions {
    const read = ts.readConfigFile(join(here, 'tsconfig.json'), (path) => ts.sys.readFile(path));
    return ts.parseJsonConfigFileContent(read.config, ts.sys, here).options;
}

/** A program over the files `roots`, with `written` read in place of what is on disk. */
function programOf(roots: readonly string[], written: ReadonlyMap<string, string>): ts.Program {
    const compilerOptions = options();
    const disk = ts.createCompilerHost(compilerOptions);
    const host = ts.createCompilerHost(compilerOptions);
    host.fileExists = (path) => written.has(path) || disk.fileExists(path);
    host.readFile = (path) => written.get(path) ?? disk.readFile(path);
    host.getSourceFile = (path, language, ...rest) => {
        const text = written.get(path);
        return text === undefined
            ? disk.getSourceFile(path, language, ...rest)
            : ts.createSourceFile(path, text, language, true);
    };
    return ts.createProgram([...roots], compilerOptions, host);
}

/** Every source file of every package. */
const roots = globSync('*/src/**/*.ts', { cwd: here })
    .sort()
    .map((path) => join(here, path));

/**
 * Whether `path` is of a source file of a package here: below the packages, which the mutants run
 * a copy of further down, in a package's `src/`.
 */
function own(path: string): boolean {
    return path.startsWith(`${here}/`) && /^[^/]+\/src\//.test(path.slice(here.length + 1));
}

/** Whether a symbol is declared under the `src/` of a package here. */
function declaredHere(symbol: ts.Symbol | undefined): boolean {
    return (symbol?.declarations ?? []).some((declaration) =>
        own(declaration.getSourceFile().fileName),
    );
}

/** What reads one program. */
class Reader {
    readonly #checker: ts.TypeChecker;
    readonly #program: ts.Program;
    /** The classes Node's inspector asks of how each is shown. */
    readonly #inspected = new Set<ts.Symbol>();

    constructor(program: ts.Program) {
        this.#program = program;
        this.#checker = program.getTypeChecker();
        this.#findInspected();
    }

    /** What the file `path` holds that breaks either rule, each place written from `label`. */
    judge(path: string, label: string): Judged {
        const file = this.#program.getSourceFile(path);
        if (file === undefined) {
            throw new Error(`${path} is not in the program`);
        }
        const bare: string[] = [];
        const unredacted: string[] = [];
        const where = (node: ts.Node) =>
            `${label}:${String(file.getLineAndCharacterOfPosition(node.getStart()).line + 1)}`;
        const visit = (node: ts.Node): void => {
            const property = propertyOf(node);
            if (property !== undefined && this.#bare(property)) {
                bare.push(`${where(property)} ${nameOf(property)}`);
            }
            if (ts.isClassLike(node) && this.#holds(node)) {
                unredacted.push(
                    ...this.#unredacted(node).map((lacks) => `${where(node)} ${lacks}`),
                );
            }
            ts.forEachChild(node, visit);
        };
        visit(file);
        return { bare, unredacted };
    }

    /** Whether `property` is named for a credential and holds it where it may be printed. */
    #bare(property: Property): boolean {
        if (!isCredential(nameOf(property))) {
            return false;
        }
        const type = this.#checker.getTypeAtLocation(property);
        return (
            !ts.isPrivateIdentifier(property.name) &&
            !this.#redacting(type, new Set()) &&
            this.#mayHoldText(type, new Set())
        );
    }

    /** Whether `type` is, or holds, one of the `secret` package's {@link REDACTING} types. */
    #redacting(type: ts.Type, seen: Set<ts.Type>): boolean {
        if (seen.has(type)) {
            return false;
        }
        seen.add(type);
        const named = [type.symbol, type.aliasSymbol].some(
            (symbol) =>
                symbol !== undefined &&
                REDACTING.includes(symbol.name) &&
                (symbol.declarations ?? []).some((declaration) =>
                    declaration.getSourceFile().fileName.startsWith(join(here, 'secret/src/')),
                ),
        );
        return named || this.#within(type).some((held) => this.#redacting(held, seen));
    }

    /**
     * Whether `type` may hold text a caller handed over: it is text, or of a library and says
     * nothing of what it holds, or one of the types it is made of or holds may.
     */
    #mayHoldText(type: ts.Type, seen: Set<ts.Type>): boolean {
        if (seen.has(type) || (type.flags & TEXTLESS) !== 0) {
            return false;
        }
        seen.add(type);
        if (type.isUnion()) {
            return type.types.some((one) => this.#mayHoldText(one, seen));
        }
        if ((type.flags & ts.TypeFlags.Object) === 0) {
            return true;
        }
        if (declaredHere(type.aliasSymbol ?? type.symbol)) {
            return false;
        }
        const held = this.#within(type);
        return held.length === 0 || held.some((one) => this.#mayHoldText(one, seen));
    }

    /** The types `type` is made of or holds: its members, its type arguments, its elements. */
    #within(type: ts.Type): readonly ts.Type[] {
        const made =
            (type.flags & ts.TypeFlags.UnionOrIntersection) !== 0
                ? (type as ts.UnionOrIntersectionType).types
                : [];
        const reference =
            (type.flags & ts.TypeFlags.Object) !== 0 &&
            ((type as ts.ObjectType).objectFlags & ts.ObjectFlags.Reference) !== 0;
        const argued = reference ? this.#checker.getTypeArguments(type as ts.TypeReference) : [];
        return [...made, ...(type.aliasTypeArguments ?? []), ...argued];
    }

    /** Whether the class `node` holds a credential: a property named for one, held unprinted. */
    #holds(node: ts.ClassLikeDeclaration): boolean {
        return node.members.some((member) => {
            const property = propertyOf(member);
            if (property === undefined || !isCredential(nameOf(property))) {
                return false;
            }
            const type = this.#checker.getTypeAtLocation(property);
            return (
                this.#redacting(type, new Set()) ||
                (ts.isPrivateIdentifier(property.name) && this.#mayHoldText(type, new Set()))
            );
        });
    }

    /** What the class `node` lacks of what says how it is shown. */
    #unredacted(node: ts.ClassLikeDeclaration): string[] {
        const symbol = this.#checker.getSymbolAtLocation(node.name ?? node);
        const name = node.name?.text ?? 'class';
        if (symbol === undefined) {
            return [`${name} cannot be read`];
        }
        const instance = this.#checker.getDeclaredTypeOfSymbol(symbol);
        const lacks: string[] = [];
        if (instance.getProperty('toJSON') === undefined) {
            lacks.push(`${name} has no toJSON`);
        }
        if (!this.#inspectedClass(instance)) {
            lacks.push(`${name} gives Node's inspector nothing to show`);
        }
        return lacks;
    }

    /** Whether Node's inspector is told how an instance of `instance`, or of a class it extends, is shown. */
    #inspectedClass(instance: ts.Type): boolean {
        const bases = instance.isClassOrInterface() ? this.#checker.getBaseTypes(instance) : [];
        return (
            this.#inspected.has(instance.symbol) || bases.some((base) => this.#inspectedClass(base))
        );
    }

    /**
     * Every class the inspector's key is set on: as a member written with it, by
     * `Object.defineProperty` on the class's prototype, on each class a loop over a list of them
     * names, or on what a function is handed that sets it on the prototype of what it is handed.
     */
    #findInspected(): void {
        const handing = new Map<ts.Symbol, number>();
        const calls: ts.CallExpression[] = [];
        const visit = (node: ts.Node): void => {
            if (ts.isCallExpression(node)) {
                calls.push(node);
                this.#defined(node, handing);
            }
            if (
                ts.isClassElement(node) &&
                node.name !== undefined &&
                ts.isComputedPropertyName(node.name) &&
                this.#isInspector(node.name.expression)
            ) {
                const owner = ts.isClassLike(node.parent)
                    ? this.#checker.getSymbolAtLocation(node.parent.name ?? node.parent)
                    : undefined;
                if (owner !== undefined) {
                    this.#inspected.add(owner);
                }
            }
            ts.forEachChild(node, visit);
        };
        for (const file of this.#program.getSourceFiles()) {
            if (own(file.fileName)) {
                visit(file);
            }
        }
        for (const call of calls) {
            const callee = this.#resolved(call.expression);
            const at = callee === undefined ? undefined : handing.get(callee);
            const handed = at === undefined ? undefined : call.arguments[at];
            const symbol = handed === undefined ? undefined : this.#resolved(handed);
            if (symbol !== undefined) {
                this.#inspected.add(symbol);
            }
        }
    }

    /**
     * Where `call` is `Object.defineProperty(target.prototype, key, …)` with the inspector's key,
     * the class or classes `target` names, or the function whose parameter it is, kept in
     * `handing` with that parameter's place.
     */
    #defined(call: ts.CallExpression, handing: Map<ts.Symbol, number>): void {
        const [prototype, key] = call.arguments;
        const defining =
            call.expression.getText() === 'Object.defineProperty' &&
            prototype !== undefined &&
            key !== undefined &&
            ts.isPropertyAccessExpression(prototype) &&
            prototype.name.text === 'prototype' &&
            this.#isInspector(key);
        if (!defining) {
            return;
        }
        const target = this.#checker.getSymbolAtLocation(prototype.expression);
        const declaration = target?.valueDeclaration;
        if (target === undefined || declaration === undefined) {
            return;
        }
        if (ts.isClassLike(declaration)) {
            this.#inspected.add(target);
        } else if (ts.isParameter(declaration) && ts.isFunctionLike(declaration.parent)) {
            const owner = declaration.parent;
            const named = ts.isFunctionDeclaration(owner) ? owner.name : undefined;
            const symbol =
                named === undefined ? undefined : this.#checker.getSymbolAtLocation(named);
            if (symbol !== undefined) {
                handing.set(symbol, owner.parameters.indexOf(declaration));
            }
        } else if (
            ts.isVariableDeclaration(declaration) &&
            ts.isVariableDeclarationList(declaration.parent) &&
            ts.isForOfStatement(declaration.parent.parent) &&
            ts.isArrayLiteralExpression(declaration.parent.parent.expression)
        ) {
            for (const element of declaration.parent.parent.expression.elements) {
                const symbol = this.#resolved(element);
                if (symbol !== undefined) {
                    this.#inspected.add(symbol);
                }
            }
        }
    }

    /** The symbol `node` names, through an import. */
    #resolved(node: ts.Node): ts.Symbol | undefined {
        const symbol = this.#checker.getSymbolAtLocation(node);
        return symbol !== undefined && (symbol.flags & ts.SymbolFlags.Alias) !== 0
            ? this.#checker.getAliasedSymbol(symbol)
            : symbol;
    }

    /** Whether `node` is `Symbol.for('nodejs.util.inspect.custom')`, or a constant that holds it. */
    #isInspector(node: ts.Node): boolean {
        if (
            ts.isCallExpression(node) &&
            node.expression.getText() === 'Symbol.for' &&
            node.arguments.length === 1
        ) {
            const [key] = node.arguments;
            return key !== undefined && ts.isStringLiteralLike(key) && key.text === INSPECTOR;
        }
        const declaration = ts.isIdentifier(node)
            ? this.#resolved(node)?.valueDeclaration
            : undefined;
        return (
            declaration !== undefined &&
            ts.isVariableDeclaration(declaration) &&
            declaration.initializer !== undefined &&
            this.#isInspector(declaration.initializer)
        );
    }
}

/** A property: of a class, a parameter that is one, or of an interface or an object type. */
type Property = (ts.PropertyDeclaration | ts.PropertySignature | ts.ParameterDeclaration) & {
    readonly name: ts.Identifier | ts.PrivateIdentifier | ts.StringLiteral;
};

/** Whether `node` is a member of an object type written as a parameter's type: a named parameter. */
function isNamedParameter(node: ts.PropertySignature): boolean {
    const written = node.parent;
    return (
        ts.isTypeLiteralNode(written) &&
        ts.isParameter(written.parent) &&
        written.parent.type === written
    );
}

/** Whether `node` is a member of the object type a `toJSON` answers: what a class shows. */
function isShown(node: ts.PropertySignature): boolean {
    const written = node.parent;
    return (
        ts.isTypeLiteralNode(written) &&
        ts.isMethodDeclaration(written.parent) &&
        written.parent.name.getText() === 'toJSON' &&
        written.parent.type === written
    );
}

/** The name of a property, without the `#` of a private field. */
function nameOf(property: Property): string {
    return property.name.text.replace(/^#/, '');
}

/** `node` as a property with a name that is written out, where it is one. */
function propertyOf(node: ts.Node): Property | undefined {
    const property =
        ts.isPropertyDeclaration(node) ||
        (ts.isPropertySignature(node) && !isNamedParameter(node) && !isShown(node)) ||
        (ts.isParameter(node) && ts.isParameterPropertyDeclaration(node, node.parent));
    const named =
        property &&
        (ts.isIdentifier(node.name) ||
            ts.isPrivateIdentifier(node.name) ||
            ts.isStringLiteral(node.name));
    return named ? (node as Property) : undefined;
}

let read: Reader | undefined;

/** The one reader of every package's source. */
function packages(): Reader {
    read ??= new Reader(programOf(roots, new Map()));
    return read;
}

const components = [
    ...new Set(roots.map((path) => path.slice(here.length + 1).split('/')[0] ?? '')),
];

test.each(components)('no property of %s named for a credential holds it bare', (component) => {
    const reader = packages();
    const bare = roots
        .filter((path) => path.startsWith(join(here, component, 'src/')))
        .flatMap((path) => reader.judge(path, path.slice(repository.length + 1)).bare);
    expect(bare, 'hold it in a Secret or a SecretText').toEqual([]);
});

test.each(components)(
    'each class of %s that holds a credential says how it is shown',
    (component) => {
        const reader = packages();
        const unredacted = roots
            .filter((path) => path.startsWith(join(here, component, 'src/')))
            .flatMap((path) => reader.judge(path, path.slice(repository.length + 1)).unredacted);
        expect(unredacted, "define toJSON, and set the inspector's hook on the prototype").toEqual(
            [],
        );
    },
);

test.each([
    ['api_key', ['api', 'key']],
    ['apiKey', ['api', 'key']],
    ['APIKey', ['api', 'key']],
    ['TOKEN', ['token']],
    ['__private__Key_', ['private', 'key']],
    ['Sha256Digest', ['sha256', 'digest']],
    ['Apikey', ['apikey']],
    ['', []],
])('%s is read as its words, as the arch rule reads it', (name, cut) => {
    expect(words(name)).toEqual(cut);
});

test.each([
    ...[
        'ApiKey',
        'APIKey',
        'bearerToken',
        'password',
        'secret',
        'signingKeys',
        'refreshTokens',
        'jwt',
        'pin',
        'codeVerifier',
        'sessionId',
        'hmacKey',
    ].map((name) => [name, true] as const),
    ...[
        'key',
        'keyId',
        'tokenizer',
        'secretary',
        'publicKey',
        'keyApi',
        'secretName',
        'issuedTokenType',
        'spinner',
        'pinnedTo',
        'sessionIdName',
    ].map((name) => [name, false] as const),
    ['secretNameToken', true] as const,
])('whether %s is named for a credential: %s', (name, credential) => {
    expect(isCredential(name)).toBe(credential);
});

test("the words after a credential's that say what it is called are read from the list", () => {
    expect(ABOUT).toEqual(['name', 'type']);
    expect(entries.some(([first]) => first?.startsWith('-'))).toBe(false);
});

/** What a source of a package here opens with, to name the types it holds. */
const OPENING =
    "import { Secret, SecretBytes, SecretText } from '@nightworksio/lunarlight-secret';\n";

/** What says how a class is shown. */
const SHOWN = "    toJSON(): string { return ''; }\n";

const INSPECTED = (name: string) =>
    `Object.defineProperty(${name}.prototype, Symbol.for('nodejs.util.inspect.custom'), { value: () => '' });\n`;

/** Sources of a package here, each with the places in it either rule finds. */
const FIXTURES: readonly (readonly [string, string, Judged])[] = [
    [
        'text',
        'export class A { readonly token: string = ""; }',
        { bare: ['f.ts:2 token'], unredacted: [] },
    ],
    [
        'a secret',
        `export class A {\n    readonly token: Secret = Secret.of('');\n${SHOWN}}\n${INSPECTED('A')}`,
        { bare: [], unredacted: [] },
    ],
    [
        'a secret text, or none',
        `export class A {\n    bearer: SecretText | undefined;\n${SHOWN}}\n${INSPECTED('A')}`,
        { bare: [], unredacted: [] },
    ],
    [
        'a parameter that is a property',
        'export class A {\n    constructor(readonly apiKey: string) {}\n}',
        { bare: ['f.ts:3 apiKey'], unredacted: [] },
    ],
    [
        'a parameter that is not',
        'export class A { constructor(token: string) { void token; } }',
        { bare: [], unredacted: [] },
    ],
    [
        'parameters named in an object type',
        'export function f(change: { secrets?: readonly string[] }): void { void change; }',
        { bare: [], unredacted: [] },
    ],
    [
        'what a class shows',
        `export class A {\n    readonly #token = Secret.of("");\n    toJSON(): { token: string } { return { token: '' }; }\n}\n${INSPECTED('A')}`,
        { bare: [], unredacted: [] },
    ],
    [
        'what another method answers',
        'export class A { token(): { token: string } { return { token: "" }; } }',
        { bare: ['f.ts:2 token'], unredacted: [] },
    ],
    [
        "an object type within a parameter's type",
        'export function f(changes: readonly { secrets: string }[]): void { void changes; }',
        { bare: ['f.ts:2 secrets'], unredacted: [] },
    ],
    [
        'an interface',
        'export interface A { readonly password: string }',
        { bare: ['f.ts:2 password'], unredacted: [] },
    ],
    [
        'an object type',
        'export type A = { cookie?: string };',
        { bare: ['f.ts:2 cookie'], unredacted: [] },
    ],
    [
        'a quoted name',
        "export type A = { 'api_key': string };",
        { bare: ['f.ts:2 api_key'], unredacted: [] },
    ],
    [
        'a number',
        'export interface A { readonly tokensRead: number }',
        { bare: [], unredacted: [] },
    ],
    [
        'a literal',
        "export interface A { readonly token: 'none' | 'some' }",
        { bare: [], unredacted: [] },
    ],
    [
        'a function',
        'export interface A { readonly verifyToken: (a: string) => void }',
        { bare: [], unredacted: [] },
    ],
    [
        'a type of a package',
        'class Token {}\nexport interface A { readonly token?: Token }',
        { bare: [], unredacted: [] },
    ],
    [
        'a list of them',
        'class Token {}\nexport interface A { readonly tokens: readonly Token[] }',
        { bare: [], unredacted: [] },
    ],
    [
        'a list of text',
        'export interface A { readonly tokens: readonly string[] }',
        { bare: ['f.ts:2 tokens'], unredacted: [] },
    ],
    [
        'a map of text',
        'export interface A { readonly secrets: Map<number, string> }',
        { bare: ['f.ts:2 secrets'], unredacted: [] },
    ],
    [
        'a library type',
        'export interface A { readonly secret: Uint8Array }',
        { bare: ['f.ts:2 secret'], unredacted: [] },
    ],
    [
        'unknown',
        'export interface A { readonly credential: unknown }',
        { bare: ['f.ts:2 credential'], unredacted: [] },
    ],
    [
        'a list of secrets',
        'export interface A { readonly tokens: readonly Secret[] }',
        { bare: [], unredacted: [] },
    ],
    [
        'secret bytes held by a class that says nothing',
        'export class A {\n    readonly signingKey = new SecretBytes(new Uint8Array());\n}',
        {
            bare: [],
            unredacted: [
                'f.ts:2 A has no toJSON',
                "f.ts:2 A gives Node's inspector nothing to show",
            ],
        },
    ],
    [
        'the name of a secret',
        'export interface A { readonly secretName: string }',
        { bare: [], unredacted: [] },
    ],
    [
        'a private field',
        `export class A {\n    readonly #secrets: readonly string[] = [];\n${SHOWN}}\n${INSPECTED('A')}`,
        { bare: [], unredacted: [] },
    ],
    [
        'a holder that says nothing',
        'export class A {\n    readonly #token = Secret.of("");\n}',
        {
            bare: [],
            unredacted: [
                'f.ts:2 A has no toJSON',
                "f.ts:2 A gives Node's inspector nothing to show",
            ],
        },
    ],
    [
        'a holder of a private text that says nothing',
        'export class A {\n    readonly #password: string = "";\n}',
        {
            bare: [],
            unredacted: [
                'f.ts:2 A has no toJSON',
                "f.ts:2 A gives Node's inspector nothing to show",
            ],
        },
    ],
    [
        'a holder with no hook',
        `export class A {\n    readonly #token = Secret.of("");\n${SHOWN}}`,
        { bare: [], unredacted: ["f.ts:2 A gives Node's inspector nothing to show"] },
    ],
    [
        'a holder with the hook as a member',
        `const HOOK = Symbol.for('nodejs.util.inspect.custom');\nexport class A {\n    readonly #token = Secret.of("");\n${SHOWN}    [HOOK](): string { return ''; }\n}`,
        { bare: [], unredacted: [] },
    ],
    [
        'a holder with the hook set in a loop',
        `export class A {\n    readonly #token = Secret.of("");\n${SHOWN}}\nfor (const type of [A]) {\n    ${INSPECTED('type')}}`,
        { bare: [], unredacted: [] },
    ],
    [
        'a holder handed to what sets the hook',
        `function shown(type: { prototype: object }): void {\n    ${INSPECTED('type')}}\nexport class A {\n    readonly #token = Secret.of("");\n${SHOWN}}\nshown(A);`,
        { bare: [], unredacted: [] },
    ],
    [
        'a holder that extends one that says how it is shown',
        `class B {\n${SHOWN}}\n${INSPECTED('B')}export class A extends B {\n    readonly #token = Secret.of("");\n}`,
        { bare: [], unredacted: [] },
    ],
    [
        'a holder with the hook set under another key',
        `export class A {\n    readonly #token = Secret.of("");\n${SHOWN}}\nObject.defineProperty(A.prototype, Symbol.for('other'), { value: 1 });`,
        { bare: [], unredacted: ["f.ts:2 A gives Node's inspector nothing to show"] },
    ],
    [
        'a class that holds a secret under another name',
        'export class A {\n    readonly #held = Secret.of("");\n}',
        { bare: [], unredacted: [] },
    ],
];

let fixtures: Reader | undefined;

/** Each fixture's path: a file of a package here, so that what it declares is judged in it. */
const fixturePath = (at: number) => join(here, `fixture${String(at)}`, 'src', 'f.ts');

test.each(FIXTURES.map(([name, , judged], at) => [name, judged, at] as const))(
    'a source with %s is judged for what it holds',
    (_, judged, at) => {
        fixtures ??= new Reader(
            programOf(
                FIXTURES.map((__, each) => fixturePath(each)),
                new Map(
                    FIXTURES.map(([, text], each) => [fixturePath(each), `${OPENING}${text}\n`]),
                ),
            ),
        );
        expect(fixtures.judge(fixturePath(at), 'f.ts')).toEqual(judged);
    },
);
