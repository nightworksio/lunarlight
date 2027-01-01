// What this package answers for a vector of `vectors/gateway/`, whose shapes are written at the
// head of `crates/lunarlight-gateway/tests/vectors.rs`. Each case is one session, scripted, on the
// platform its first directory names, which `cases.ts` hands over as `kind`.

import { Backoff } from '@nightworksio/lunarlight-backoff';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    GatewayError,
    type HttpResponse,
    Limits,
    type Lost,
    type Unanswered,
    discord,
    slack,
} from '../src/index.ts';

/** What this package answers for `input`, by its platform. */
export function answer(input: Fields): unknown {
    const { kind, settings, draws, steps } = fields(input, ['kind', 'settings', 'draws', 'steps']);
    const chosen = fields(settings ?? {}, SETTINGS);
    const random = source(list(draws).map(number));
    const scripted = list(steps).map((step) => fields(step, STEPS));
    switch (text(kind)) {
        case 'discord':
            return discordSession(chosen, random, scripted);
        case 'slack':
            return slackSession(chosen, random, scripted);
        default:
            throw new TypeError(`no platform ${String(kind)}`);
    }
}

const SETTINGS = [
    'token',
    'domains',
    'backoff',
    'hello_ms',
    'renew_before_ms',
    'lasts_at_most_ms',
    'limits',
    'intents',
    'os',
    'browser',
    'device',
    'shard',
    'gateway',
    'resume_from',
    'caller_waits',
    'api',
    'agent',
];

const STEPS = [
    'at_ms',
    'start',
    'tick',
    'stop',
    'suspend',
    'resumable',
    'standing',
    'frame',
    'closed',
    'send',
    'answer',
    'acknowledge',
    'link',
];

/** A source of random bytes that gives each of `draws` as two bytes, big-endian, and throws once they run out. */
function source(draws: number[]) {
    const bytes = draws.flatMap((drawn) => [drawn >> 8, drawn & 0xff]);
    return (into: Uint8Array) => {
        if (bytes.length < into.length) {
            throw new Error('no more bytes');
        }
        into.set(bytes.splice(0, into.length));
    };
}

/** The backoff and the limits the settings name, each the default where they name none. */
function common(settings: Fields): { readonly backoff: Backoff; readonly limits: Limits } {
    const waits = settings['backoff'];
    const bounds = settings['limits'];
    let backoff = Backoff.STANDARD;
    if (waits !== undefined) {
        const { first_ms, longest_ms, jitter } = fields(waits, [
            'first_ms',
            'longest_ms',
            'jitter',
        ]);
        backoff = new Backoff(number(first_ms), number(longest_ms), jitter === true);
    }
    let limits = new Limits();
    if (bounds !== undefined) {
        const { bytes, depth } = fields(bounds, ['bytes', 'depth']);
        limits = new Limits().bytes(number(bytes)).depth(number(depth));
    }
    return { backoff, limits };
}

/** Each step's answer, or the kind of the error it threw, with when the session next wants the time. */
function stepped<E>(
    steps: readonly Fields[],
    deadline: () => Date | undefined,
    each: (step: Fields, at: Date) => E[] | Fields,
    shown: (effect: E) => unknown,
): unknown[] {
    return steps.map((step) => {
        const at = new Date(number(step['at_ms']));
        try {
            const answered = each(step, at);
            if (!Array.isArray(answered)) {
                return { ...answered, deadline_ms: deadline()?.getTime() ?? null };
            }
            return { out: answered.map(shown), deadline_ms: deadline()?.getTime() ?? null };
        } catch (error) {
            if (!(error instanceof GatewayError)) {
                throw error;
            }
            return { error: error.kind, deadline_ms: deadline()?.getTime() ?? null };
        }
    });
}

/** A connection lost for `cause`, and the `wait` before the next, as a vector writes it. */
function lost(cause: Lost, wait: number): Record<string, unknown> {
    const shown: Record<string, unknown> = { cause: cause.kind, wait_ms: wait };
    switch (cause.kind) {
        case 'closed':
            return { ...shown, code: cause.code ?? null };
        case 'unaddressed':
            return { ...shown, status: cause.status, said: cause.answered ?? null };
        case 'unanswered':
            return { ...shown, unanswered: cause.unanswered };
        default:
            return shown;
    }
}

/** What a session stopped for, as a vector writes it. */
function stopped(error: GatewayError): unknown {
    return {
        stop: {
            kind: error.kind,
            ...(error.closeCode === undefined ? {} : { code: error.closeCode }),
            ...(error.status === undefined ? {} : { status: error.status }),
            ...(error.answered === undefined ? {} : { said: error.answered }),
        },
    };
}

function discordSession(
    settings: Fields,
    random: (into: Uint8Array) => void,
    steps: readonly Fields[],
): unknown[] {
    const { backoff, limits } = common(settings);
    let chosen = new discord.Settings().backoff(backoff).limits(limits);
    if (settings['hello_ms'] !== undefined) {
        chosen = chosen.helloWithin(number(settings['hello_ms']));
    }
    if (settings['domains'] !== undefined) {
        chosen = chosen.domains(list(settings['domains']).map(text));
    }
    if (settings['gateway'] !== undefined) {
        chosen = chosen.gateway(text(settings['gateway']));
    }
    if (settings['caller_waits'] === true) {
        chosen = chosen.callerWaits();
    }
    let identify = new discord.Identify(number(settings['intents'] ?? 0)).properties(
        optional(settings['os']) ?? 'test',
        optional(settings['browser']) ?? 'test',
        optional(settings['device']) ?? 'test',
    );
    if (settings['shard'] !== undefined) {
        const [id, count] = list(settings['shard']).map(number);
        identify = identify.shard(id ?? 0, count ?? 0) ?? identify;
    }
    const token = Secret.of(optional(settings['token']) ?? 'discord-bot-token');
    let session: discord.Session;
    if (settings['resume_from'] === undefined) {
        session = new discord.Session(token, identify, chosen, random);
    } else {
        const { session_id, sequence, url } = fields(settings['resume_from'], [
            'session_id',
            'sequence',
            'url',
        ]);
        const left = new discord.Resumable(
            Secret.of(text(session_id)),
            number(sequence),
            url === null ? undefined : text(url),
        );
        session = discord.Session.resumeFrom(token, identify, chosen, random, left);
    }
    return stepped(
        steps,
        () => session.deadline(),
        (step, at): discord.Effect[] | Fields => {
            if (step['resumable'] === true) {
                const resumable = session.resumable();
                return {
                    resumable:
                        resumable === undefined
                            ? null
                            : {
                                  session_id: resumable.sessionId().expose(),
                                  sequence: resumable.sequence(),
                                  url: resumable.url() ?? null,
                              },
                };
            }
            if (step['standing'] === true) {
                return {
                    standing: { beat_ms: session.beatEvery() ?? null, taken_up: session.takenUp() },
                };
            }
            if (step['start'] === true) {
                return session.start(at);
            }
            if (step['tick'] === true) {
                return session.tick(at);
            }
            if (step['stop'] === true) {
                return session.stop();
            }
            if (step['suspend'] === true) {
                return session.suspend();
            }
            if (step['frame'] !== undefined) {
                return session.received(at, text(step['frame']));
            }
            if ('closed' in step) {
                return session.closed(
                    at,
                    step['closed'] === null ? undefined : number(step['closed']),
                );
            }
            if (step['send'] !== undefined) {
                const { op, d } = fields(step['send'], ['op', 'd']);
                return session.send(at, number(op), JSON.stringify(d));
            }
            throw new TypeError('a Discord step this runner does not know');
        },
        (effect) => {
            switch (effect.act) {
                case 'connect':
                    return { connect: effect.url };
                case 'send':
                    return { send: JSON.parse(effect.frame.expose()) as unknown };
                case 'close':
                    return { close: effect.code };
                case 'dispatch':
                    return {
                        dispatch: {
                            name: effect.dispatch.name(),
                            sequence: effect.dispatch.sequence() ?? null,
                            data: JSON.parse(effect.dispatch.data()) as unknown,
                        },
                    };
                case 'lost':
                    return { lost: lost(effect.cause, effect.wait) };
                case 'stop':
                    return stopped(effect.error);
            }
        },
    );
}

/** What the request for a connection came to, as a step writes it. */
function slackAnswer(answer: unknown): HttpResponse | Unanswered {
    const { status, headers, body, unanswered } = fields(answer, [
        'status',
        'headers',
        'body',
        'unanswered',
    ]);
    if (unanswered !== undefined) {
        return text(unanswered) as Unanswered;
    }
    return {
        status: number(status),
        headers: list(headers).map((pair) => {
            const [name, value] = list(pair).map(text);
            return [name ?? '', value ?? ''] as const;
        }),
        body: optional(body) ?? '',
    };
}

function slackSession(
    settings: Fields,
    random: (into: Uint8Array) => void,
    steps: readonly Fields[],
): unknown[] {
    const { backoff, limits } = common(settings);
    let chosen = new slack.Settings().backoff(backoff).limits(limits);
    if (settings['hello_ms'] !== undefined) {
        chosen = chosen.helloWithin(number(settings['hello_ms']));
    }
    if (settings['domains'] !== undefined) {
        chosen = chosen.domains(list(settings['domains']).map(text));
    }
    if (settings['renew_before_ms'] !== undefined) {
        chosen = chosen.renewBefore(number(settings['renew_before_ms']));
    }
    if (settings['lasts_at_most_ms'] !== undefined) {
        chosen = chosen.lastsAtMost(number(settings['lasts_at_most_ms']));
    }
    if (settings['api'] !== undefined) {
        chosen = chosen.api(text(settings['api']));
    }
    if (settings['agent'] !== undefined) {
        chosen = chosen.agent(text(settings['agent']));
    }
    const session = new slack.Session(
        Secret.of(optional(settings['token']) ?? 'slack-app-token'),
        chosen,
        random,
    );
    let newest = 0;
    return stepped(
        steps,
        () => session.deadline(),
        (step, at): slack.Effect[] => {
            const link = step['link'] === undefined ? newest : number(step['link']);
            let effects: slack.Effect[];
            if (step['start'] === true) {
                effects = session.start();
            } else if (step['tick'] === true) {
                effects = session.tick(at);
            } else if (step['stop'] === true) {
                effects = session.stop();
            } else if (step['frame'] !== undefined) {
                effects = session.received(at, link, text(step['frame']));
            } else if (step['closed'] !== undefined) {
                const closed = step['closed'];
                effects = session.closed(at, link, closed === true ? undefined : number(closed));
            } else if (step['answer'] !== undefined) {
                effects = session.answered(at, slackAnswer(step['answer']));
            } else if (step['acknowledge'] !== undefined) {
                const { envelope_id, payload } = fields(step['acknowledge'], [
                    'envelope_id',
                    'payload',
                ]);
                effects = session.acknowledge(
                    text(envelope_id),
                    // A payload of `null` is none, as Rust reads an `Option` of JSON.
                    payload === undefined || payload === null ? undefined : JSON.stringify(payload),
                );
            } else {
                throw new TypeError('a Slack step this runner does not know');
            }
            for (const effect of effects) {
                if (effect.act === 'connect') {
                    newest = effect.link;
                }
            }
            return effects;
        },
        (effect) => {
            switch (effect.act) {
                case 'open':
                    return {
                        open: {
                            method: effect.request.method,
                            url: effect.request.url.expose(),
                            headers: effect.request.headers.map(([name, value]) => [
                                name,
                                value.expose(),
                            ]),
                        },
                    };
                case 'connect':
                    return { connect: { link: effect.link, url: effect.address.expose() } };
                case 'send':
                    return {
                        send: {
                            link: effect.link,
                            frame: JSON.parse(effect.frame.expose()) as unknown,
                        },
                    };
                case 'close':
                    return { close: { link: effect.link, code: effect.code } };
                case 'hello':
                    return { hello: { connections: effect.connections ?? null } };
                case 'envelope':
                    return {
                        envelope: {
                            id: effect.envelope.id(),
                            kind: effect.envelope.kind(),
                            payload: JSON.parse(effect.envelope.payload()) as unknown,
                            accepts_response_payload: effect.envelope.acceptsResponsePayload(),
                            retry_attempt: effect.envelope.retryAttempt(),
                            retry_reason: effect.envelope.retryReason() ?? null,
                        },
                    };
                case 'lost':
                    return {
                        lost: { ...lost(effect.cause, effect.wait), link: effect.link ?? null },
                    };
                case 'stop':
                    return stopped(effect.error);
            }
        },
    );
}
