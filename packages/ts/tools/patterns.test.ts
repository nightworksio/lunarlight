// No pattern of a package takes time that grows with the square of a stranger's text.
//
// A regular expression that is not anchored is tried at every place of a text, one after the other.
// Where it begins with a run, such as `[ \t]+` or `\s*`, and something after the run can still fail,
// as `$` does before any other character, each try reads the run on from where it starts, and then
// fails: a run of n characters is read n times over, and a header of a megabyte takes minutes. So
// every regular expression literal under a package's `src/` is read with the TypeScript compiler,
// parsed here, and refused where one of its alternatives begins so. A pattern that is anchored by
// `^`, sticky, or that opens with a lookbehind which a run's own characters fail, such as
// `(?<![ \t])[ \t]+$`, is tried once per run, and passes.
//
// The parse knows what a pattern of these packages is made of, and no more: groups, lookarounds,
// classes, escapes, alternatives and quantifiers. A pattern made at run time, by `new RegExp`, is
// not read.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** One part of a pattern: what it matches, and how often. */
interface Term {
    /** An anchor or a lookaround matches no character, and can fail where it stands. */
    readonly kind: 'one' | 'group' | 'assertion';
    readonly min: number;
    readonly max: number;
    /** The alternatives of a group or a lookaround. */
    readonly alternatives: readonly (readonly Term[])[];
}

/** The alternatives of the regular expression `source`, its flags `flags`. */
export function parsed(source: string, flags: string): Term[][] {
    const nested = flags.includes('v');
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
            return { kind: 'one', min: 1, max: 1, alternatives: [] };
        };
        if (
            sign === '^' ||
            sign === '$' ||
            source.startsWith('\\b', at) ||
            source.startsWith('\\B', at)
        ) {
            at += sign === '\\' ? 2 : 1;
            return { kind: 'assertion', min: 1, max: 1, alternatives: [] };
        }
        if (sign === '(') {
            const look = /^\(\?<?[=!]/.exec(source.slice(at))?.[0];
            const opened =
                look ?? /^\((?:\?(?:<[^>=!]*>|[a-z-]*:))?/.exec(source.slice(at))?.[0] ?? '(';
            at += opened.length;
            const inner = alternatives();
            at += 1;
            return {
                kind: look === undefined ? 'group' : 'assertion',
                min: 1,
                max: 1,
                alternatives: inner,
            };
        }
        if (sign === '[') {
            let depth = 0;
            do {
                const next = source[at] ?? ']';
                at += next === '\\' ? 2 : 1;
                depth += next === '[' && (depth === 0 || nested) ? 1 : next === ']' ? -1 : 0;
            } while (depth > 0 && at < source.length);
            return { kind: 'one', min: 1, max: 1, alternatives: [] };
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
    return rest.some((term) => term.kind === 'assertion' || term.min > 0);
}

/** Whether `alternative`, followed by `rest`, begins with a run that something after it can fail. */
function runFirst(alternative: readonly Term[], rest: readonly Term[]): boolean {
    const [first, ...after] = alternative;
    if (first === undefined || first.kind === 'assertion') {
        return false;
    }
    if (first.kind === 'group' && first.max === 1) {
        return first.alternatives.some((inner) => runFirst(inner, [...after, ...rest]));
    }
    return first.max === Infinity && fails([...after, ...rest]);
}

/** Whether the regular expression `source` with `flags` is read again from every place of a run. */
export function quadratic(source: string, flags: string): boolean {
    return (
        !flags.includes('y') &&
        parsed(source, flags).some((alternative) => runFirst(alternative, []))
    );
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

test('no pattern reads a run again from each of its characters', () => {
    const all = literals();
    expect(all.length).toBeGreaterThan(100);
    expect(
        all
            .filter(([, source, flags]) => quadratic(source, flags))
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
        [String.raw`\bx+$`, ''],
        [String.raw`[[a-z]--[aeiou]]x+$`, 'v'],
        [String.raw`(?<name>a)\k<name>+`, 'u'],
    ] as const) {
        expect(quadratic(source, flags), source).toBe(false);
    }
});
