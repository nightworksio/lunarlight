// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The name is the report's, such as acme doctor; each number is of the checks that came out that way. */
export function counted(name: string, failed: number | bigint, warned: number | bigint, ok: number | bigint, skipped: number | bigint): said.Message {
    return new said.Message('doctor.counted', `${name}: ${failed} failed, ${warned} warned, ${ok} ok, ${skipped} skipped`, [
        said.publicly('name', said.text(name)),
        said.publicly('failed', said.whole(failed)),
        said.publicly('warned', said.whole(warned)),
        said.publicly('ok', said.whole(ok)),
        said.publicly('skipped', said.whole(skipped)),
    ]);
}

/** Each number is of the checks that came out that way. */
export function tally(failed: number | bigint, warned: number | bigint, ok: number | bigint, skipped: number | bigint): said.Message {
    return new said.Message('doctor.tally', `${failed} failed, ${warned} warned, ${ok} ok, ${skipped} skipped`, [
        said.publicly('failed', said.whole(failed)),
        said.publicly('warned', said.whole(warned)),
        said.publicly('ok', said.whole(ok)),
        said.publicly('skipped', said.whole(skipped)),
    ]);
}

/** A report written within a number of bytes leaves out the checks that do not fit. */
export function leftOut(limit: number | bigint, left: number | bigint, total: number | bigint): said.Message {
    return new said.Message('doctor.left_out', `Left out to fit in ${limit} bytes: ${left} of ${total} checks.`, [
        said.publicly('limit', said.whole(limit)),
        said.publicly('left', said.whole(left)),
        said.publicly('total', said.whole(total)),
    ]);
}

/** It is said of a check that was given a time to answer within. ms is milliseconds, and stays as it is. */
export function lateWhat(millis: number | bigint): said.Message {
    return new said.Message('doctor.late.what', `The check gave no answer within ${millis} ms.`, [
        said.publicly('millis', said.whole(millis)),
    ]);
}

/** It is what it means that a check did not answer in time. */
export function lateMeans(): said.Message {
    return new said.Message('doctor.late.means', 'What it looks at may wait on a service that does not answer, so what it would have found is not known.');
}

/** It is what to do about a check that did not answer in time. */
export function lateTodo(): said.Message {
    return new said.Message('doctor.late.todo', 'Find out what it waits on, or give it more time.');
}

/** It names a part of a finding, before what it says. What is what the check saw. */
export function fieldWhat(): said.Message {
    return new said.Message('doctor.field.what', 'what');
}

/** It names a part of a finding, before what it says. Means is what it means. */
export function fieldMeans(): said.Message {
    return new said.Message('doctor.field.means', 'means');
}

/** It names a part of a finding, before what it says. Todo is what to do about it. */
export function fieldTodo(): said.Message {
    return new said.Message('doctor.field.todo', 'todo');
}

/** It names a part of a finding, before what it says. At is where in a file it points. */
export function fieldAt(): said.Message {
    return new said.Message('doctor.field.at', 'at');
}

/** It names a part of a finding, before what it says. The id is the check's own name. */
export function fieldId(): said.Message {
    return new said.Message('doctor.field.id', 'id');
}

/** It names a part of a finding, before what it says. Evidence is what the check saw that led to its finding. */
export function fieldEvidence(): said.Message {
    return new said.Message('doctor.field.evidence', 'evidence');
}

/** It describes, in a SARIF report, the folder the doctor looks at. SARIF is a format for the findings of a tool. */
export function root(): said.Message {
    return new said.Message('doctor.root', 'The root of what the doctor looks at, which every file is written from.');
}
