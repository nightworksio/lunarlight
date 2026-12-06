// What this package answers, here and inside workerd: for a vector of `vectors/problem/`, what it
// expects, and for a line the Rust crate answered, everything the probe in `rust/probe` writes, as a
// digest.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Code,
    type Severity,
    FAILURE,
    Problem,
    Withholder,
    exitsWith,
    explained,
    folded,
    isSecret,
    login,
    withheld,
    withheldBy,
    withheldText,
    withoutCredentials,
    withoutQuery,
} from '../src/index.ts';

/**
 * What this package answers for `input`: a problem's document and exit code, a list of problems
 * folded, whether a declaration explains its code, or the digest of a line.
 */
export function answer(input: Fields): unknown {
    if ('line' in input) {
        return digest(canonical(answered(text(fields(input, ['line'])['line']))));
    }
    if ('problem' in input) {
        const problem = written(fields(input, ['problem'])['problem']);
        return { document: problem.toJSON(), exit: problem.exit };
    }
    if ('problems' in input) {
        return folded(list(fields(input, ['problems'])['problems']).map(written)).map((one) => ({
            code: one.problem.code.toString(),
            what: one.problem.what,
            times: one.times,
            said: one.said() ?? null,
        }));
    }
    const { code, status, title, docs, exit } = fields(input, [
        'code',
        'status',
        'title',
        'docs',
        'severity',
        'exit',
    ]);
    return (
        explained(text(code), status as number, text(title), text(docs)) &&
        exitsWith((exit ?? FAILURE) as number)
    );
}

/** The problem a vector writes. */
function written(value: unknown): Problem {
    const { declared, what, means, todo, detail, retry_after_ms, cause } = fields(value, [
        'declared',
        'what',
        'means',
        'todo',
        'detail',
        'retry_after_ms',
        'cause',
    ]);
    const { code, status, title, docs, index, severity, exit } = fields(declared, [
        'code',
        'status',
        'title',
        'docs',
        'index',
        'severity',
        'exit',
    ]);
    const declaredCode = Code.declared({
        code: text(code),
        status: status as number,
        title: text(title),
        docs: text(docs),
        index: text(index),
        severity: optional(severity) as Severity | undefined,
        exit: exit as number | undefined,
    });
    return new Problem(declaredCode, text(what), text(means), text(todo), optional(detail), {
        retryAfterMs: retry_after_ms as number | undefined,
        cause: cause === undefined ? undefined : written(cause),
    });
}

const worded = Withholder.of('(set, not shown)') ?? Withholder.of();

/** What this package makes of `line`, in the shape the probe writes. */
export function answered(line: string): unknown {
    return {
        withheld: withheld(line),
        text: withheldText(line),
        query: withoutQuery(line),
        credentials: withoutCredentials(line),
        none: withheldBy(line, () => false),
        all: withheldBy(line, () => true),
        secret: isSecret(line),
        login: login(line) ?? null,
        worded: worded.withheldText(line),
        marker: Withholder.of(line) !== undefined,
    };
}

/** `value` as JSON whose fields are in one order. */
export function canonical(value: unknown): string {
    return JSON.stringify(value, (_, held: unknown) =>
        typeof held === 'object' && held !== null && !Array.isArray(held)
            ? Object.fromEntries(Object.entries(held).sort())
            : held,
    );
}

/** A short digest of `text`: FNV-1a of its UTF-16 units, which is enough to tell two apart. */
export function digest(text: string): string {
    let hash = 0x811c_9dc5;
    for (let at = 0; at < text.length; at++) {
        hash = Math.imul(hash ^ text.charCodeAt(at), 0x0100_0193);
    }
    return (hash >>> 0).toString(16).padStart(8, '0');
}
