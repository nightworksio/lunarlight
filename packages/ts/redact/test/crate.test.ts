// What the Rust crate answers, this package answers, for every input of `rust/inputs.ts`.
//
// The crate answers through the program in `rust/probe`, which is built here with cargo, into the
// repository's `target`, and asked every input at once on each run, so the comparison is with the
// crate as it is in this tree and never with answers written down from an older one. Cargo has
// nothing to do once it is built, and the program answers in a fraction of a second.

import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { repository } from '../../tools/files.ts';
import { Redactor } from '../src/index.ts';
import { RULES, answered, canonical, inputs } from './rust/inputs.ts';

/** Where the probe is, from the repository's root: in this package, not in a copy of it. */
const PROBE = 'packages/ts/redact/test/rust/probe';

/** The answers of the Rust crate to `given`, each as one text whose fields are in order. */
function probed(given: readonly unknown[]): string[] {
    const target = join(repository, 'target');
    const built = spawnSync(
        'cargo',
        ['build', '--locked', '--quiet', '--manifest-path', join(repository, PROBE, 'Cargo.toml')],
        {
            encoding: 'utf8',
            env: { ...process.env, CARGO_TARGET_DIR: target },
            stdio: ['ignore', 'inherit', 'pipe'],
        },
    );
    if (built.status !== 0) {
        throw new Error(`the probe of ${PROBE} is not built:\n${built.stderr}`);
    }
    const run = spawnSync(join(target, 'debug', 'lunarlight-redact-probe'), {
        input: given.map((input) => JSON.stringify(input)).join('\n'),
        encoding: 'utf8',
        maxBuffer: 2 ** 30,
        stdio: ['pipe', 'pipe', 'pipe'],
    });
    if (run.status !== 0) {
        throw new Error(`the probe failed:\n${run.stderr}`);
    }
    return run.stdout
        .trimEnd()
        .split('\n')
        .map((line) => canonical(JSON.parse(line)));
}

test('what the Rust crate answers, this package answers', { timeout: 600_000 }, () => {
    const redactors = {
        standard: new Redactor(RULES.standard),
        settings: new Redactor(RULES.settings),
        odd: new Redactor(RULES.odd),
    };
    const given = inputs();
    const rust = probed(given);
    expect(rust).toHaveLength(given.length);
    const differ = given.flatMap((input, at) => {
        const ours = answered(redactors, input);
        return ours === rust[at] ? [] : [{ input, rust: rust[at], ours }];
    });
    expect(differ).toEqual([]);
});
