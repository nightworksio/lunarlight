// Every mutant that is passed over says why. Stryker takes `// Stryker disable` with nothing after
// it, and a reader then cannot tell a mutant that changes no answer from a test nobody wrote: so a
// comment that disables one names the mutators, and gives its reason after a colon.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** What a reason is at the least: a few words, and not a mark standing in for them. */
const REASON = /^: \S+( \S+){2,}/;

/**
 * Each comment of `source` that disables mutants without saying why, by its line: `Stryker disable`
 * with `next-line` or without, then the mutators or `all`, then a colon and the reason. A comment
 * that restores them needs none.
 */
export function unexplained(source: string): string[] {
    return source.split('\n').flatMap((line, at) => {
        const comment = /Stryker disable\b(.*)$/.exec(line)?.[1];
        if (comment === undefined) {
            return [];
        }
        const said = /^(?: next-line)? [A-Za-z]+(?:,[A-Za-z]+)*(.*)$/.exec(comment)?.[1];
        return said !== undefined && REASON.test(said) ? [] : [`${at + 1}: ${line.trim()}`];
    });
}

test('a comment that disables mutants names them and says why after a colon', () => {
    const fine = [
        'const a = 1;',
        '// Stryker disable next-line StringLiteral: the message is caught below and never read.',
        '    // Stryker disable next-line ConditionalExpression,EqualityOperator: the check saves the work alone.',
        '// Stryker disable all: this file is generated from the data.',
        '// Stryker disable StringLiteral: every message here is for a person.',
        '// Stryker restore all',
        '// Stryker restore StringLiteral',
        'const stryker = "Stryker disables nothing here";',
    ];
    expect(unexplained(fine.join('\n'))).toEqual([]);
});

test.each([
    '// Stryker disable next-line StringLiteral',
    '// Stryker disable next-line all',
    '// Stryker disable all',
    '// Stryker disable',
    '// Stryker disable next-line',
    '// Stryker disable next-line StringLiteral:',
    '// Stryker disable next-line StringLiteral: ',
    '// Stryker disable next-line StringLiteral: equivalent',
    '// Stryker disable next-line StringLiteral: not needed',
    '// Stryker disable next-line StringLiteral:the message is never read',
    '// Stryker disable next-line StringLiteral - the message is never read',
    '// Stryker disable next-line StringLiteral the message is never read',
    '// Stryker disable next-line: the message is never read',
    '// Stryker disable next-line StringLiteral, EqualityOperator: the two are never read',
    '/* Stryker disable all */',
    'const a = 1; // Stryker disable next-line StringLiteral',
])('%s is refused', (line) => {
    expect(unexplained(`const a = 1;\n${line}\nconst b = 2;`)).toEqual([`2: ${line.trim()}`]);
});

test('every disabled mutant of the packages says why', () => {
    const files = globSync(['*/src/**/*.ts', 'tools/*.ts'], { cwd: here }).filter(
        (path) => path !== 'tools/mutants.test.ts',
    );
    expect(files.length).toBeGreaterThan(50);
    const bare = files.flatMap((path) =>
        unexplained(readFileSync(join(here, path), 'utf8')).map((found) => `${path}:${found}`),
    );
    expect(bare).toEqual([]);
});

/** What a configuration of vitest holds that the test below reads. */
interface Configured {
    default: { test?: { include?: string[] } };
}

/** The configuration in `file`, a plain JavaScript module beside the packages. */
async function configured(file: string): Promise<Configured['default']> {
    return ((await import(pathToFileURL(join(here, file)).href)) as Configured).default;
}

test('the mutants are run against every test of what Stryker mutates, and no other', async () => {
    const mutants = await configured('vitest.mutants.config.js');
    const plain = await configured('vitest.config.js');
    const tests = (include: string[] | undefined): string[] =>
        globSync(include ?? [], { cwd: here }).sort();
    const run = tests(mutants.test?.include);
    expect(run).toEqual(tests(['*/test/**/*.test.ts', 'tools/vectors.test.ts']));
    expect(run.length).toBeGreaterThan(50);
    expect(tests(plain.test?.include).filter((path) => !run.includes(path))).toEqual(
        tests(['tools/*.test.ts']).filter((path) => path !== 'tools/vectors.test.ts'),
    );
});
