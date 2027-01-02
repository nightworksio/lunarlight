// What this package answers, here and inside workerd, for a vector of `vectors/problem/`.

import { Backoff } from '@nightworksio/lunarlight-backoff';
import {
    type Argument,
    type Given,
    Said,
    Sentence,
    list as texts,
    nested,
    publicly,
    text as said,
} from '@nightworksio/lunarlight-said';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';

import {
    Code,
    type Severity,
    type Came,
    FAILURE,
    Problem,
    Remedy,
    Retry,
    type State,
    Step,
    exitsWith,
    explained,
    folded,
    meansSomething,
} from '../src/index.ts';

/**
 * What this package answers for `input`: a problem's document and exit code, a list of problems
 * folded, a retry's wait and sentence, or whether a declaration explains its code.
 */
export function answer(input: Fields): unknown {
    if ('retry' in input) {
        return retried(input);
    }
    if ('words' in input) {
        return told(input);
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
            said: one.timesSaid()?.english ?? null,
        }));
    }
    const { code, status, title, docs, exit, means } = fields(input, [
        'code',
        'status',
        'title',
        'docs',
        'severity',
        'exit',
        'means',
    ]);
    return (
        explained(text(code), status as number, text(title), text(docs)) &&
        exitsWith((exit ?? FAILURE) as number) &&
        meansSomething(optional(means))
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
    return { wait_ms: wait ?? null, said: tried.stillFailing(attempt as number)?.english ?? null };
}

/** The problem a vector writes. */
function written(value: unknown): Problem {
    const {
        declared,
        what,
        means,
        todo,
        detail,
        retry_after_ms,
        cause,
        members,
        state,
        todo_at,
        remedies,
        steps,
        marking_detail,
    } = fields(value, [
        'declared',
        'what',
        'means',
        'todo',
        'detail',
        'retry_after_ms',
        'cause',
        'members',
        'state',
        'todo_at',
        'remedies',
        'steps',
        'marking_detail',
    ]);
    const {
        code,
        status,
        title,
        docs,
        index,
        severity,
        exit,
        means: meant,
    } = fields(declared, ['code', 'status', 'title', 'docs', 'index', 'severity', 'exit', 'means']);
    const declaredCode = Code.declared({
        code: text(code),
        status: status as number,
        title: text(title),
        docs: text(docs),
        index: text(index),
        severity: optional(severity) as Severity | undefined,
        exit: exit as number | undefined,
        means: optional(meant),
    });
    let problem = new Problem(declaredCode, text(what), text(means), text(todo), optional(detail), {
        retryAfterMs: retry_after_ms as number | undefined,
        cause: cause === undefined ? undefined : written(cause),
    });
    if (state !== undefined) {
        problem = problem.inState(text(state) as State);
    }
    if (todo_at !== undefined) {
        problem = problem.todoAt(text(todo_at));
    }
    for (const one of list(remedies ?? [])) {
        const { action, place } = fields(one, ['action', 'place']);
        problem = problem.orTry(new Remedy(text(action), optional(place)));
    }
    if (steps !== undefined) {
        problem = problem.withSteps(list(steps).map(stepped));
    }
    if (marking_detail === true) {
        problem = problem.markingDetail();
    }
    return list(members ?? []).reduce<Problem>((held, member) => {
        const [name, value] = list(member);
        return held.withMember(text(name), text(value));
    }, problem);
}

/** The step a vector writes. */
function stepped(value: unknown): Step {
    const { name, came, because, lasting } = fields(value, ['name', 'came', 'because', 'lasting']);
    return new Step(text(name), text(came) as Came, {
        because: optional(because),
        lasting: lasting === true,
    });
}

/** What a problem of sentences says in English, and in the words of a language. */
function told(input: Fields): unknown {
    const { problem, words } = fields(input, ['problem', 'words']);
    const made = saying(problem);
    const held = new Map(Object.entries(words as Record<string, string>));
    const other = made.translated((one) => filled(held, one.toJSON()));
    return { text: made.document(), told: other?.document() ?? null, whole: made.isToldWhole };
}

/** The problem of sentences a vector writes, with what led to it. */
function saying(problem: unknown): Problem {
    const { declared, what, means, todo, remedies, steps, cause } = fields(problem, [
        'declared',
        'what',
        'means',
        'todo',
        'remedies',
        'steps',
        'cause',
    ]);
    const { code, status, title, title_id, docs, index } = fields(declared, [
        'code',
        'status',
        'title',
        'title_id',
        'docs',
        'index',
    ]);
    const known = Code.declared({
        code: text(code),
        status: status as number,
        title: text(title),
        titleId: optional(title_id),
        docs: text(docs),
        index: text(index),
    });
    let made = Problem.saying(known, sentence(what), sentence(means), sentence(todo));
    for (const one of list(remedies ?? [])) {
        const { action, place } = fields(one, ['action', 'place']);
        made = made.orTry(new Remedy(wording(action), optional(place)));
    }
    made = made.withSteps(
        list(steps ?? []).map((one) => {
            const { name, came } = fields(one, ['name', 'came']);
            return new Step(wording(name), text(came) as Came);
        }),
    );
    return cause === undefined ? made : made.causedBy(saying(cause));
}

/** `words` for what `one` says, each argument in the place of its name. */
function filled(
    words: ReadonlyMap<string, string>,
    one: ReturnType<Said['toJSON']>,
): string | undefined {
    return Object.entries(one.arguments).reduce<string | undefined>((held, [name, value]) => {
        const shown = shownIn(words, value);
        return shown === undefined ? undefined : held?.replaceAll(`{${name}}`, () => shown);
    }, words.get(one.id));
}

/** An argument as `words` hold it: a text, a list of them, a message, or one that is withheld. */
function shownIn(words: ReadonlyMap<string, string>, value: unknown): string | undefined {
    if (value instanceof Said) {
        return filled(words, value.toJSON());
    }
    return Array.isArray(value) ? value.join(', ') : text(value ?? 'withheld');
}

/** An argument as a vector writes one: a text, a list of them, or a message. */
function argument(value: unknown): Argument {
    if (typeof value === 'string') {
        return said(value);
    }
    if (Array.isArray(value)) {
        return texts(value.map(text));
    }
    const { id, arguments: given } = fields(value, ['id', 'arguments']);
    return nested(new Said(text(id), givenOf(given)));
}

function givenOf(value: unknown): Given[] {
    const held = Object.entries((value ?? {}) as Record<string, unknown>);
    return held.map(([name, one]) => publicly(name, argument(one)));
}

/** A text a vector writes as one, or as the sentence it is. */
function wording(value: unknown): string | Sentence {
    return typeof value === 'string' ? value : sentence(value);
}

function sentence(value: unknown): Sentence {
    const { id, english, arguments: given } = fields(value, ['id', 'english', 'arguments']);
    return new Sentence(text(id), text(english), givenOf(given));
}
