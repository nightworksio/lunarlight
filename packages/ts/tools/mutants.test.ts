// No mutant of the packages is passed over. One that no test kills is a test nobody wrote, or code
// that can be written so that the mutant cannot arise, and a reader cannot tell which from a comment
// that says it changes no answer. Stryker takes a `Stryker disable` comment, or a pattern of its
// configuration, as leave to pass one over, so neither is anywhere it mutates.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** Each line of `source` that tells Stryker to pass over a mutant, by its number. */
export function disabling(source: string): string[] {
    return source
        .split('\n')
        .flatMap((line, at) =>
            /Stryker\s+disable\b/i.test(line) ? [`${at + 1}: ${line.trim()}`] : [],
        );
}

test.each([
    '// Stryker disable next-line StringLiteral: the message is caught below and never read.',
    '    // Stryker disable next-line ConditionalExpression,EqualityOperator: the check saves the work.',
    '// Stryker disable all: this file is generated from the data.',
    '// Stryker disable StringLiteral',
    '// Stryker disable',
    '/* Stryker disable all */',
    '//Stryker disable next-line all',
    '// stryker  disable next-line all',
    'const a = 1; // Stryker disable next-line StringLiteral',
])('%s passes over a mutant, and is found', (line) => {
    expect(disabling(`const a = 1;\n${line}\nconst b = 2;`)).toEqual([`2: ${line.trim()}`]);
});

test('a comment that restores the mutants, and words that only start like one, are not found', () => {
    const fine = [
        'const a = 1;',
        '// Stryker restore all',
        '// Stryker restore StringLiteral',
        'const stryker = "Stryker disables nothing here";',
    ];
    expect(disabling(fine.join('\n'))).toEqual([]);
});

test('no mutant of the packages is passed over', () => {
    const files = globSync(['*/src/**/*.ts', 'tools/*.ts', '*.js'], { cwd: here }).filter(
        (path) => path !== 'tools/mutants.test.ts',
    );
    expect(files.length).toBeGreaterThan(50);
    const found = files.flatMap((path) =>
        disabling(readFileSync(join(here, path), 'utf8')).map((line) => `${path}:${line}`),
    );
    expect(found).toEqual([]);
});

/** What the configuration of Stryker holds that the test below reads. */
interface Stryker {
    default: {
        mutate?: string[];
        mutator?: unknown;
        ignorers?: unknown;
        ignoreStatic?: unknown;
        thresholds?: { high?: number; low?: number; break?: number };
    };
}

test('Stryker mutates all the source and passes over none of it', async () => {
    const configuration = (
        (await import(pathToFileURL(join(here, 'stryker.config.js')).href)) as Stryker
    ).default;
    expect(configuration.mutate).toEqual(['*/src/**/*.ts', 'tools/vectors.ts']);
    expect([configuration.mutator, configuration.ignorers, configuration.ignoreStatic]).toEqual([
        undefined,
        undefined,
        undefined,
    ]);
    expect(configuration.thresholds).toEqual({ high: 100, low: 100, break: 100 });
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
