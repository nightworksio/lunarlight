// Writes `expected.json` from the answers of the Rust crate, through the program in `probe`.
//
//     node problem/test/rust/expect.ts
//
// It builds the program with cargo, into the workspace's `target`, or into CARGO_TARGET_DIR.

import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { canonical, digest } from '../answer.ts';
import { inputs } from './inputs.ts';

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const given = inputs();
const run = spawnSync(
    'cargo',
    ['run', '--quiet', '--release', '--manifest-path', here('probe/Cargo.toml')],
    {
        input: given.map((line) => JSON.stringify(line)).join('\n'),
        encoding: 'utf8',
        maxBuffer: 2 ** 30,
        env: { CARGO_TARGET_DIR: here('../../../../../target'), ...process.env },
        stdio: ['pipe', 'pipe', 'inherit'],
    },
);
if (run.status !== 0) {
    throw new Error('the probe failed');
}
const answers = run.stdout.trimEnd().split('\n');
if (answers.length !== given.length) {
    throw new Error(`the probe answered ${answers.length} of ${given.length}`);
}
const digests = answers.map((answer) => digest(canonical(JSON.parse(answer))));
writeFileSync(here('expected.json'), written(digests));

/**
 * `digests` as a JSON array, ten to a line: one to a line runs past the cap on a file's lines, and
 * a line of ten still shows a change as the few lines it changes. Prettier would put each on its
 * own line again, so `.prettierignore` names the file.
 */
function written(digests: string[]): string {
    const lines: string[] = [];
    for (let at = 0; at < digests.length; at += 10) {
        lines.push(
            `  ${digests
                .slice(at, at + 10)
                .map((each) => JSON.stringify(each))
                .join(', ')}`,
        );
    }
    return `[\n${lines.join(',\n')}\n]\n`;
}
