// What this package answers for a vector of `vectors/pace/`, whose shapes are written at the head of
// `crates/lunarlight-pace/tests/vectors.rs`. The kind of a case is its first directory, which
// `cases.ts` hands over as `kind`.

import { StoppedClock, StoppedTimer, type Timer } from '@nightworksio/lunarlight-clock';
import {
    HttpError,
    type HttpResponse,
    UNANSWERED,
    type Unanswered,
} from '@nightworksio/lunarlight-http';

import { Scripted } from '../../tools/flows.ts';
import { rejected } from '../../tools/thrown.ts';
import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    Allowance,
    type Answer,
    Backoff,
    Budget,
    Currency,
    Failure,
    GivenUp,
    Hint,
    Jitter,
    Pace,
    Rate,
    type Reserved,
    Retry,
    Retrying,
    outcome,
} from '../src/index.ts';
import { answer as answerOf, request } from './scripted.ts';

/** Where the run of a `send/` case starts, on a clock only its waits move. */
const START = 1_700_000_000_000;

/** What this package answers for `input`, by its kind. */
export async function answer(input: Fields): Promise<unknown> {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'again':
            return again(rest);
        case 'send':
            return send(rest);
        case 'outcome': {
            const read = fields(rest, ['hints', 'reset', 'answer']);
            const reset = read['reset'] !== false;
            const counted = outcome(answered(read['answer']), hints(read['hints']), reset);
            return {
                outcome: counted.kind,
                after_ms: counted.kind === 'throttled' ? (counted.after ?? null) : null,
            };
        }
        case 'allowance':
            return allowed(rest);
        case 'paced':
            return paced(rest);
        case 'failure':
            return failed(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The retry `value` describes, the standard one where it is left out. */
function retry(value: unknown): Retry {
    if (value === undefined) {
        return Retry.STANDARD;
    }
    const read = fields(value, ['attempts', 'wait_ms', 'longest_ms', 'timed_out', 'reset']);
    return new Retry({
        attempts: number(read['attempts']),
        wait: number(read['wait_ms']),
        longest: number(read['longest_ms']),
        timedOut: read['timed_out'] === true,
        reset: read['reset'] !== false,
    });
}

/** The hints `value` lists, none where it is left out. */
function hints(value: unknown): Hint[] {
    return list(value).map((each) => {
        const read = fields(each, ['path', 'unit', 'rate_limited']);
        const path = list(read['path']).map(text);
        const limited = optional(read['rate_limited']);
        if (limited !== undefined) {
            return Hint.rateLimited(path, limited);
        }
        switch (optional(read['unit'])) {
            case 'seconds':
                return Hint.seconds(path);
            case 'millis':
                return Hint.millis(path);
            default:
                throw new TypeError(`no such hint: ${JSON.stringify(each)}`);
        }
    });
}

/** The kind of going unanswered `value` names. */
function unanswered(value: unknown): Unanswered {
    const kind = text(value);
    if (!(UNANSWERED as readonly string[]).includes(kind)) {
        throw new TypeError(`no such kind of unanswered: ${kind}`);
    }
    return kind as Unanswered;
}

/** The answer `value` describes, as a sender hands it back. */
function answered(value: unknown): Answer {
    const read = fields(value, ['status', 'headers', 'body', 'unanswered']);
    if (read['unanswered'] !== undefined) {
        return new HttpError(
            unanswered(read['unanswered']),
            'https://api.example/notes',
            'the vector says so',
        );
    }
    const headers = list(read['headers']).map((pair) => {
        const [name, field] = list(pair);
        return [text(name), text(field)] as const;
    });
    return { status: number(read['status']), headers, body: optional(read['body']) ?? '' };
}

/** The wait, asked of the answer and of what was heard of it, which are one decision and answer alike. */
function again(rest: Fields): unknown {
    const read = fields(rest, ['retry', 'hints', 'sent', 'answer']);
    const asked = retry(read['retry']);
    const told = hints(read['hints']);
    const sent = number(read['sent']);
    const answer = answered(read['answer']);
    const wait = asked.again(sent, answer, told);
    const heard = asked.againHeard(sent, answer instanceof HttpError ? answer.kind : answer, told);
    if (heard !== wait) {
        throw new Error(`what was heard is decided otherwise: ${heard} where ${wait}`);
    }
    return { wait_ms: wait ?? null };
}

/** A source of random bytes that hands out the two bytes of each of `draws` in turn, and none once they run out. */
function drawn(draws: readonly number[]): (bytes: Uint8Array) => void {
    const left = draws.flatMap((each) => [each >> 8, each & 0xff]);
    return (bytes) => {
        if (left.length < bytes.length) {
            throw new RangeError('no more draws were made');
        }
        bytes.set(left.splice(0, bytes.length));
    };
}

/** A request sent until it is not sent again, its sendings answered in turn. */
async function send(rest: Fields): Promise<unknown> {
    const read = fields(rest, [
        'retry',
        'hints',
        'method',
        'repeatable',
        'deadline_ms',
        'deadline_read',
        'jitter',
        'untimed',
        'answers',
    ]);
    const http = new Scripted(...list(read['answers']).map(answered));
    const clock = new StoppedClock(new Date(START));
    const timer = new StoppedTimer(clock);
    const after = (ms: unknown) => new Date(START + number(ms));
    let retrying: Retrying<StoppedClock | undefined>;
    if (read['untimed'] === true) {
        if (read['retry'] !== undefined) {
            throw new TypeError('a sender with no timer is given no retry');
        }
        retrying = Retrying.once(http.send);
    } else {
        let timed = new Retrying(http.send, clock, timer, retry(read['retry']));
        if (read['deadline_ms'] !== undefined) {
            timed = timed.until(after(read['deadline_ms']));
        }
        if (read['deadline_read'] !== undefined) {
            const steps = list(read['deadline_read']).map((step) =>
                fields(step, ['from_ms', 'deadline_ms']),
            );
            timed = timed.untilRead(() => {
                const passed = clock.now().getTime() - START;
                const deadline = steps.findLast((step) => number(step['from_ms']) <= passed)?.[
                    'deadline_ms'
                ];
                return deadline === undefined || deadline === null ? undefined : after(deadline);
            });
        }
        retrying = timed;
    }
    for (const hint of hints(read['hints'])) {
        retrying = retrying.hinted(hint);
    }
    if (read['jitter'] !== undefined) {
        const jitter = fields(read['jitter'], ['percent', 'draws']);
        const percent = Jitter.percent(number(jitter['percent']));
        if (percent === undefined) {
            throw new TypeError('no such jitter');
        }
        retrying = retrying.jittered(percent, drawn(list(jitter['draws']).map(number)));
    }
    const sending = request(optional(read['method']) ?? 'GET').with({
        repeatable: read['repeatable'] === true,
    });
    let came: unknown;
    try {
        const response: HttpResponse = await retrying.send(sending);
        came = { status: response.status };
    } catch (error) {
        const { kind, attempts } = error as HttpError;
        came = { unanswered: kind, attempts };
    }
    // Every answer the case scripts is the answer to a sending.
    http.finish();
    return { sent: http.sent.length, waits_ms: timer.waits(), answer: came };
}

/** What an allowance holds after each step of a case. */
function allowed(rest: Fields): unknown {
    const read = fields(rest, ['most', 'steps']);
    const allowance = new Allowance(Currency.TOKENS, number(read['most']));
    const reserved: (Reserved | undefined)[] = [];
    const taken = (place: unknown) => {
        const made = reserved[number(place)];
        if (made === undefined) {
            throw new TypeError('the step names a reservation that is out');
        }
        reserved[number(place)] = undefined;
        return made;
    };
    return list(read['steps']).map((each) => {
        const step = fields(each, [
            'reserve',
            'spend',
            'count',
            'settle',
            'actual',
            'release',
            'drop',
        ]);
        let refused: number | null = null;
        try {
            if (step['reserve'] !== undefined) {
                reserved.push(undefined);
                reserved[reserved.length - 1] = allowance.reserve(number(step['reserve']));
            } else if (step['spend'] !== undefined) {
                allowance.spend(number(step['spend']));
            } else if (step['count'] !== undefined) {
                allowance.count(number(step['count']));
            } else if (step['settle'] !== undefined) {
                taken(step['settle']).settle(number(step['actual']));
            } else if (step['release'] !== undefined) {
                taken(step['release']).release();
            } else if (step['drop'] !== undefined) {
                taken(step['drop']).drop();
            } else {
                throw new TypeError('a step does one thing');
            }
        } catch (error) {
            if (!(error instanceof Error) || !('left' in error)) {
                throw error;
            }
            refused = number(error.left);
        }
        return {
            refused,
            spent: allowance.spent(),
            held: allowance.held(),
            left: allowance.left(),
        };
    });
}

/** What a request of a `paced/` case is given up with. */
const GIVEN_UP = new Error('given up');

/**
 * The requests of a `paced/` case in turn, through one pace: each sent and answered, or given up
 * while it waits for its turn, as its wait begins. A wait given up moves the clock by nothing, as
 * one let go of in Rust does, so it is never taken.
 */
async function paced(rest: Fields): Promise<unknown> {
    const read = fields(rest, ['every_ms', 'burst', 'requests', 'steps']);
    const steps = list(read['steps']).map(text);
    // An answer for each step, as many as could be sent.
    const http = new Scripted(...steps.map(() => answerOf(200)));
    const clock = new StoppedClock(new Date(START));
    const stopped = new StoppedTimer(clock);
    const waits: number[] = [];
    let giving: AbortController | undefined;
    const timer: Timer = {
        sleep: (milliseconds) => {
            waits.push(milliseconds);
            if (giving === undefined) {
                return stopped.sleep(milliseconds);
            }
            giving.abort(GIVEN_UP);
            return new Promise<void>(() => undefined);
        },
    };
    const burst = read['burst'] === undefined ? 1 : number(read['burst']);
    const budget =
        read['requests'] === undefined
            ? Budget.UNLIMITED
            : Budget.UNLIMITED.requests(number(read['requests']));
    const rate = new Rate(number(read['every_ms']), burst);
    const pace = new Pace(http.send, clock, timer, rate, budget);
    const answers: unknown[] = [];
    for (const step of steps) {
        const waited = waits.length;
        let refused = false;
        if (step === 'sent') {
            try {
                await pace.send(request());
            } catch (error) {
                if (!(error instanceof HttpError)) {
                    throw error;
                }
                refused = true;
            }
        } else if (step === 'given_up') {
            giving = new AbortController();
            const sending = pace.send(request(), { signal: giving.signal });
            if ((await rejected(sending)) !== GIVEN_UP) {
                throw new Error('a request given up waits for its turn');
            }
            giving = undefined;
        } else {
            throw new TypeError(`no such step: ${step}`);
        }
        answers.push({ wait_ms: refused ? null : (waits[waited] ?? 0), sent: pace.sent() });
    }
    return answers;
}

/** The failure `value` makes, as it says it was made. */
function made(value: unknown): Failure {
    const read = fields(value, ['made', 'reason', 'after_ms', 'retry', 'hints', 'answer']);
    const reason = text(read['reason']);
    const how = text(read['made']);
    switch (how) {
        case 'again':
            return Failure.again(reason);
        case 'after':
            return Failure.after(reason, number(read['after_ms']));
        case 'never':
            return Failure.never(reason);
        case 'answered':
            return Failure.answered(
                reason,
                answered(read['answer']),
                retry(read['retry']),
                hints(read['hints']),
            );
        default:
            throw new TypeError(`no such failure: ${how}`);
    }
}

/** How long a piece of work waits before its next try, or why it is tried no more. */
function failed(rest: Fields): unknown {
    const read = fields(rest, ['failure', 'attempt', 'most', 'backoff', 'longest_ms', 'draw']);
    let backoff = new Backoff(1000, 60_000);
    if (read['backoff'] !== undefined) {
        const waits = fields(read['backoff'], ['first_ms', 'longest_ms', 'jitter']);
        backoff = new Backoff(
            number(waits['first_ms']),
            number(waits['longest_ms']),
            waits['jitter'] === true,
        );
    }
    const failure = made(read['failure']);
    const draw = read['draw'] === undefined ? undefined : number(read['draw']);
    let decided: unknown;
    try {
        const wait = failure.decide(
            number(read['attempt']),
            number(read['most']),
            backoff,
            number(read['longest_ms']),
            draw,
        );
        decided = { wait_ms: wait };
    } catch (error) {
        if (!(error instanceof GivenUp)) {
            throw error;
        }
        decided = { given_up: { kind: error.kind, said: error.said } };
    }
    return {
        kind: failure.kind,
        passes: failure.passes,
        named_ms: failure.named ?? null,
        decided,
    };
}
