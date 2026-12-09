// No pattern of a package takes time that grows with the square of a stranger's text, or a frame
// of the stack for each time a group is repeated over it.
//
// A regular expression that is not anchored is tried at every place of a text, one after the other.
// Where it can begin with a run, such as `[ \t]+` or `\s*`, and something after the run can still
// fail, as `$` does before any other character, each try reads the run on from where it starts, and
// then fails: a run of n characters is read n times over, and a header of a megabyte takes minutes.
// What can match nothing in front of a run, as `-?`, `\B` or a lookahead, is read past, as a try
// reads past it at every place. And a group repeated without bound takes a frame of V8's stack each
// time, so a long enough text throws a RangeError. So every regular expression literal under a
// package's `src/` is read with the TypeScript compiler, parsed here, and refused where it does
// either. A run held by `^` without the `m` flag, a sticky pattern, or a negative lookbehind of the
// run's own characters, such as `(?<![ \t])[ \t]+$`, is tried once, and passes; `^` under `m` holds
// at every line, and another lookbehind can hold within the run.
//
// The parse knows what a pattern of these packages is made of, and no more: groups, lookarounds,
// classes, escapes, alternatives and quantifiers. A pattern made at run time, by `new RegExp`, is
// not read.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** A group repeated at most this often is held to a bound no text can push. */
const MOST_REPEATED = 64;

/** One part of a pattern: what it matches, and how often. */
interface Term {
    /**
     * A lookaround or a boundary matches no character, and can fail where it stands or hold at
     * every place of a run; `^` without the `m` flag is an anchor, which holds at one place of a
     * text; and a negative lookbehind holds within a run only where its text is not the run's.
     */
    readonly kind: 'one' | 'group' | 'assertion' | 'anchor' | 'behind';
    readonly min: number;
    readonly max: number;
    /** The alternatives of a group or a lookaround. */
    readonly alternatives: readonly (readonly Term[])[];
    /** What a character is written as, or what a lookbehind holds, as written. */
    readonly text: string;
}

/** The alternatives of the regular expression `source`, its flags `flags`. */
export function parsed(source: string, flags: string): Term[][] {
    const nested = flags.includes('v');
    const lines = flags.includes('m');
    let at = 0;
    const alternatives = (): Term[][] => {
        const all: Term[][] = [[]];
        while (at < source.length && source[at] !== ')') {
            if (source[at] === '|') {
                at += 1;
                all.push([]);
            } else {
                all[all.length - 1]?.push(quantified(atom()));
            }
        }
        return all;
    };
    const atom = (): Term => {
        const sign = source[at] ?? '';
        const one = (length: number): Term => {
            at += length;
            return {
                kind: 'one',
                min: 1,
                max: 1,
                alternatives: [],
                text: source.slice(at - length, at),
            };
        };
        if (
            sign === '^' ||
            sign === '$' ||
            source.startsWith('\\b', at) ||
            source.startsWith('\\B', at)
        ) {
            at += sign === '\\' ? 2 : 1;
            const kind = sign === '^' && !lines ? 'anchor' : 'assertion';
            return { kind, min: 1, max: 1, alternatives: [], text: '' };
        }
        if (sign === '(') {
            const look = /^\(\?<?[=!]/.exec(source.slice(at))?.[0];
            const opened =
                look ?? /^\((?:\?(?:<[^>=!]*>|[a-z-]*:))?/.exec(source.slice(at))?.[0] ?? '(';
            at += opened.length;
            const from = at;
            const inner = alternatives();
            const text = source.slice(from, at);
            at += 1;
            return {
                kind: look === undefined ? 'group' : look === '(?<!' ? 'behind' : 'assertion',
                min: 1,
                max: 1,
                alternatives: inner,
                text,
            };
        }
        if (sign === '[') {
            const from = at;
            let depth = 0;
            do {
                const next = source[at] ?? ']';
                at += next === '\\' ? 2 : 1;
                depth += next === '[' && (depth === 0 || nested) ? 1 : next === ']' ? -1 : 0;
            } while (depth > 0 && at < source.length);
            return { kind: 'one', min: 1, max: 1, alternatives: [], text: source.slice(from, at) };
        }
        if (sign === '\\') {
            const escape =
                /^\\(?:[pPk]\{[^}]*\}|k<[^>]*>|u\{[^}]*\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|c.|.)/u;
            return one(escape.exec(source.slice(at))?.[0].length ?? 1);
        }
        return one(1);
    };
    const quantified = (term: Term): Term => {
        const found = /^(?:([*+?])|\{(\d+)(?:(,)(\d*))?\})\??/.exec(source.slice(at));
        if (found === null) {
            return term;
        }
        at += found[0].length;
        const [, sign, least, comma, most] = found;
        const min = sign === undefined ? Number(least) : sign === '+' ? 1 : 0;
        const max =
            sign === '?'
                ? 1
                : sign !== undefined || (comma !== undefined && most === '')
                  ? Infinity
                  : Number(most ?? least);
        return { ...term, min, max };
    };
    return alternatives();
}

/** Whether a try can still fail in `rest` once the run before it has been read. */
function fails(rest: readonly Term[]): boolean {
    return rest.some((term) => term.min > 0);
}

/** Whether `term` can match no character. */
function empty(term: Term): boolean {
    return (
        term.min === 0 ||
        term.kind === 'assertion' ||
        term.kind === 'behind' ||
        (term.kind === 'group' && term.alternatives.some((inner) => inner.every(empty)))
    );
}

/**
 * Whether `alternative`, followed by `rest`, can begin with a run that something after it can
 * fail. What can match nothing in front of the run is read past, as a try reads past it at every
 * place: only an anchor, or a negative lookbehind of the run's own text, holds a run to one try.
 */
function runFirst(alternative: readonly Term[], rest: readonly Term[]): boolean {
    const terms = [...alternative, ...rest];
    for (const [at, term] of terms.entries()) {
        const after = terms.slice(at + 1);
        const next = after[0];
        const once = term.kind === 'behind' && next?.max === Infinity && next.text === term.text;
        if (term.kind === 'anchor' || once) {
            return false;
        }
        const run =
            term.kind === 'group' && term.max === 1
                ? term.alternatives.some((inner) => runFirst(inner, after))
                : term.max === Infinity && fails(after);
        if (run) {
            return true;
        }
        if (!empty(term)) {
            return false;
        }
    }
    return false;
}

/**
 * Whether a group of `alternatives` is repeated without bound: each time it is, V8 takes a frame of
 * its stack, so a group repeated over a stranger's text throws a RangeError after some millions.
 */
function repeats(alternatives: readonly (readonly Term[])[]): boolean {
    return alternatives.some((alternative) =>
        alternative.some(
            (term) =>
                (term.kind === 'group' && term.max > MOST_REPEATED) || repeats(term.alternatives),
        ),
    );
}

/** Whether the regular expression `source` with `flags` is read again from every place of a run. */
export function quadratic(source: string, flags: string): boolean {
    return (
        !flags.includes('y') &&
        parsed(source, flags).some((alternative) => runFirst(alternative, []))
    );
}

/** Whether the regular expression `source` with `flags` repeats a group without bound. */
export function repeated(source: string, flags: string): boolean {
    return repeats(parsed(source, flags));
}

/** Every regular expression literal under the packages' `src/`, as where it is and its text. */
function literals(): [string, string, string][] {
    const found: [string, string, string][] = [];
    for (const path of globSync('*/src/**/*.ts', { cwd: here }).sort()) {
        const file = ts.createSourceFile(
            path,
            readFileSync(join(here, path), 'utf8'),
            ts.ScriptTarget.Latest,
            true,
        );
        const visit = (node: ts.Node): void => {
            if (ts.isRegularExpressionLiteral(node)) {
                const text = node.text;
                const end = text.lastIndexOf('/');
                const line = file.getLineAndCharacterOfPosition(node.getStart()).line + 1;
                found.push([`${path}:${String(line)}`, text.slice(1, end), text.slice(end + 1)]);
            }
            ts.forEachChild(node, visit);
        };
        visit(file);
    }
    return found;
}

test('no pattern reads a run again from each of its characters, or repeats a group', () => {
    const all = literals();
    expect(all.length).toBeGreaterThan(100);
    expect(
        all
            .filter(([, source, flags]) => quadratic(source, flags) || repeated(source, flags))
            .map(([place, source]) => `${place}: /${source}/`),
    ).toEqual([]);
});

test('a pattern that begins with a run something after can fail is told from one that is tried once per run', () => {
    for (const source of [
        String.raw`[ \t]+$`,
        String.raw`^[ \t]+|[ \t]+$`,
        String.raw`\s*#`,
        String.raw`[^;]*;`,
        String.raw`(?:\s+)$`,
        String.raw`(?:a|\d+)x`,
        String.raw`[a-z]{2,}\b`,
        String.raw`[\]\\]+(?=x)`,
        String.raw`-?[ \t]+$`,
        String.raw`(?:ab|)[ \t]+$`,
        String.raw`\B[ \t]+$`,
        String.raw`\bx+$`,
        String.raw`(?=[ \t])[ \t]+$`,
        String.raw`(?<=[ \t])[ \t]+$`,
        String.raw`(?<!a)[ \t]+$`,
    ]) {
        expect(quadratic(source, 'u'), source).toBe(true);
    }
    for (const [source, flags] of [
        [String.raw`^[ \t]+$`, ''],
        [String.raw`^[ \t]+|(?<![ \t])[ \t]+$`, 'g'],
        [String.raw`[A-Z]+`, 'g'],
        [String.raw`[^;]*;?`, ''],
        [String.raw`%[0-9A-Fa-f]{2}|[^%]+|%`, 'gu'],
        [String.raw`={1,2}$`, 'u'],
        [String.raw`[ \t]+$`, 'y'],
        [String.raw`^-?[ \t]+$`, ''],
        [String.raw`-?(?<![ \t])[ \t]+$`, ''],
        [String.raw`[[a-z]--[aeiou]]x+$`, 'v'],
        [String.raw`(?<name>a)\k<name>+`, 'u'],
    ] as const) {
        expect(quadratic(source, flags), source).toBe(false);
    }
});

test('`^` holds a run to one try only without the `m` flag', () => {
    expect(quadratic(String.raw`^\s*#`, 'm')).toBe(true);
    expect(quadratic(String.raw`^[ \t]*#`, 'mu')).toBe(true);
    expect(quadratic(String.raw`^\s*#`, 'u')).toBe(false);
});

test('a group repeated without bound is told from one repeated within it', () => {
    for (const source of [
        String.raw`^(?:(?=[a-z])\p{L})*$`,
        String.raw`^(?:ab)+$`,
        String.raw`^(?:ab){1,65}$`,
        String.raw`^(?:a(?:bc)*)?$`,
    ]) {
        expect(repeated(source, 'u'), source).toBe(true);
    }
    for (const source of [
        String.raw`^(?:[0-9]{1,3}\.){3}[0-9]{1,3}$`,
        String.raw`^(?:ab){1,64}$`,
        String.raw`^\p{L}[^\P{Ll}\P{L}]*$`,
        String.raw`^(?=a+)b*$`,
    ]) {
        expect(repeated(source, 'u'), source).toBe(false);
    }
});
