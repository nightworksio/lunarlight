// What this package answers, here and inside workerd, for a vector of `vectors/problem/`.

import { Backoff } from '@nightworksio/lunarlight-backoff';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Code,
    type Severity,
    FAILURE,
    Problem,
    Retry,
    exitsWith,
    explained,
    folded,
} from '../src/index.ts';

/**
 * What this package answers for `input`: a problem's document and exit code, a list of problems
 * folded, a retry's wait and sentence, or whether a declaration explains its code.
 */
export function answer(input: Fields): unknown {
    if ('retry' in input) {
        return retried(input);
    }
    if ('problem' in input) {
        const problem = written(fields(input, ['problem'])['problem']);
        const text = problem.document();
        return { document: JSON.parse(text) as unknown, text, exit: problem.exit };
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

/**
 * The wait a retry asks for after `attempt` attempts and how the failure then reads. A draw outside
 * 16 bits is refused as `out_of_range`.
 */
function retried(input: Fields): unknown {
    const { retry, attempt, draw } = fields(input, ['retry', 'attempt', 'draw']);
    const { attempts, backoff } = fields(retry, ['attempts', 'backoff']);
    const waits =
        backoff === undefined ? undefined : fields(backoff, ['first_ms', 'longest_ms', 'jitter']);
    const tried = new Retry(
        attempts as number,
        waits === undefined
            ? undefined
            : new Backoff(
                  waits['first_ms'] as number,
                  waits['longest_ms'] as number,
                  waits['jitter'] === true,
              ),
    );
    let wait: number | undefined;
    try {
        wait = tried.again(attempt as number, (draw ?? undefined) as number | undefined);
    } catch (refused) {
        if (refused instanceof RangeError) {
            throw Object.assign(new Error('the draw is outside 16 bits'), { kind: 'out_of_range' });
        }
        throw refused;
    }
    return { wait_ms: wait ?? null, said: tried.said(attempt as number) ?? null };
}

/** The problem a vector writes. */
function written(value: unknown): Problem {
    const { declared, what, means, todo, detail, retry_after_ms, cause, members } = fields(value, [
        'declared',
        'what',
        'means',
        'todo',
        'detail',
        'retry_after_ms',
        'cause',
        'members',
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
    const problem = new Problem(
        declaredCode,
        text(what),
        text(means),
        text(todo),
        optional(detail),
        {
            retryAfterMs: retry_after_ms as number | undefined,
            cause: cause === undefined ? undefined : written(cause),
        },
    );
    return list(members ?? []).reduce<Problem>((held, member) => {
        const [name, value] = list(member);
        return held.withMember(text(name), text(value));
    }, problem);
}
