// What this package answers for a vector of `vectors/version/bump/`, `pattern/` or `message/`,
// whose shape is written at the head of `crates/lunarlight-version/tests/vectors.rs`. The kind of a
// case is its directory, which `cases.ts` hands over as `kind`.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import {
    BumpPattern,
    bumpSize,
    bumpsComplete,
    readBump,
    readBumps,
    semverStep,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'bump': {
            const bump = readBump(text(fields(rest, ['title'])['title']));
            return bump === undefined
                ? null
                : { ...bump, from: bump.from ?? null, to: bump.to ?? null };
        }
        case 'pattern': {
            const input = fields(rest, ['pattern', 'title']);
            const bump = new BumpPattern(text(input['pattern'])).read(text(input['title']));
            return bump === undefined
                ? null
                : {
                      package: bump.package,
                      from: bump.from ?? null,
                      to: bump.to ?? null,
                      size: bumpSize(bump) ?? null,
                  };
        }
        case 'message': {
            const bumps = readBumps(text(fields(rest, ['message'])['message']));
            return bumps === undefined
                ? null
                : {
                      group: bumps.group ?? null,
                      declared: bumps.declared ?? null,
                      updates: bumps.updates.map((update) => ({
                          package: update.bump.package,
                          from: update.bump.from ?? null,
                          to: update.bump.to ?? null,
                          dependency_type: update.dependencyType ?? null,
                          update_type: update.updateType ?? null,
                          group: update.group ?? null,
                          evidence: update.evidence,
                          semver_step: semverStep(update) ?? null,
                      })),
                      left_out: bumps.leftOut,
                      complete: bumpsComplete(bumps),
                  };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
