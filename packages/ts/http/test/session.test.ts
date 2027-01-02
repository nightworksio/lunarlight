// A session a service opens, kept and carried on each request, and opened again once refused.
import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Bound, Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { driven, each, get } from '../../tools/flows.ts';
import {
    type Flow,
    HANDED,
    type HttpRequest,
    type HttpResponse,
    Jar,
    SIGNED_OUT,
    Session,
    SessionError,
    headerIn,
    httpRequest,
    misdirected,
    replacing,
} from '../src/index.ts';

function signIn(): HttpRequest {
    return httpRequest({
        method: 'POST',
        url: SecretText.of('https://api.example/login'),
        body: Secret.of('user=ada&password=hunter2'),
    });
}

function answer(status: number, ...headers: (readonly [string, string])[]): HttpResponse {
    return { status, headers, body: '' };
}

function jar(): Jar {
    return new Jar(new StoppedClock(new Date(0)));
}

type Seen = readonly [string, string | null, string | null];

/** What a request carries of a session: its method and URL, its cookies, and its `header`. */
function seen(request: HttpRequest, header: string): Seen {
    const shown = (name: string) => headerIn(request, name)?.expose() ?? null;
    return [`${request.method} ${request.url.expose()}`, shown('Cookie'), shown(header)];
}

function line(what: string, cookie: string | null = null, header: string | null = null): Seen {
    return [what, cookie, header];
}

/** `flow` run against `answers` in turn: each request sent, as `seen` reads it, and its outcome. */
function ran<T>(
    flow: Flow<T>,
    header: string,
    answers: readonly HttpResponse[],
): { sent: Seen[]; found?: T; failed?: SessionError } {
    const { sent, came } = driven(flow, answers[Symbol.iterator]());
    const seenOf = sent.map((request) => seen(request, header));
    if (came === undefined) {
        throw new Error(`the flow asked for more than was answered: ${JSON.stringify(seenOf)}`);
    }
    return 'found' in came
        ? { sent: seenOf, found: came.found }
        : { sent: seenOf, failed: came.failed as SessionError };
}

const LOGIN = 'POST https://api.example/login';

test('a session is signed in to once and its cookie carried on each request', () => {
    const session = Session.signingIn(jar(), signIn());
    expect(session.isOpen()).toBe(false);
    expect(
        ran(session.signed(each('https://api.example/a', 'https://api.example/b')), 'X-Token', [
            answer(204, ['Set-Cookie', 'SESSION=s1; Path=/']),
            answer(200),
            answer(200),
        ]),
    ).toEqual({
        sent: [
            line(LOGIN),
            line('GET https://api.example/a', 'SESSION=s1'),
            line('GET https://api.example/b', 'SESSION=s1'),
        ],
        found: [200, 200],
    });
    expect(session.isOpen()).toBe(true);
    expect(ran(session.signed(each('https://api.example/c')), 'X-Token', [answer(200)])).toEqual({
        sent: [line('GET https://api.example/c', 'SESSION=s1')],
        found: [200],
    });
});

test('a request refused for its session is sent again once signed in again', () => {
    const session = Session.signingIn(jar(), signIn());
    expect(
        ran(session.signed(each('https://api.example/a', 'https://api.example/b')), 'X-Token', [
            answer(204, ['Set-Cookie', 'SESSION=s1']),
            answer(200),
            answer(401),
            answer(204, ['Set-Cookie', 'SESSION=s2']),
            answer(200),
        ]),
    ).toEqual({
        sent: [
            line(LOGIN),
            line('GET https://api.example/a', 'SESSION=s1'),
            line('GET https://api.example/b', 'SESSION=s1'),
            // The cookie the refused session rode in is let go before the sign-in again, which
            // carries none of it.
            line(LOGIN),
            line('GET https://api.example/b', 'SESSION=s2'),
        ],
        found: [200, 200],
    });
});

test('a session signed in to again keeps the cookies no sign-in set', () => {
    const session = Session.signingIn(jar(), signIn());
    const { sent } = ran(
        session.signed(each('https://api.example/a', 'https://api.example/b')),
        'X-Token',
        [
            answer(204, ['Set-Cookie', 'SESSION=s1']),
            answer(200, ['Set-Cookie', 'lang=nl']),
            answer(401),
            answer(204, ['Set-Cookie', 'SESSION=s2']),
            answer(200),
        ],
    );
    expect(sent.slice(3)).toEqual([
        line(LOGIN, 'lang=nl'),
        line('GET https://api.example/b', 'lang=nl; SESSION=s2'),
    ]);
});

test('a session cookie a later answer renews is let go all the same', () => {
    const session = Session.signingIn(jar(), signIn());
    const { sent } = ran(
        session.signed(each('https://api.example/a', 'https://api.example/b')),
        'X-Token',
        [
            answer(204, ['Set-Cookie', 'SESSION=s1']),
            // The service renews the id under the same name, domain and path.
            answer(200, ['Set-Cookie', 'SESSION=s1b']),
            answer(401),
            answer(204, ['Set-Cookie', 'SESSION=s2']),
            answer(200),
        ],
    );
    expect(sent.slice(2)).toEqual([
        line('GET https://api.example/b', 'SESSION=s1b'),
        line(LOGIN),
        line('GET https://api.example/b', 'SESSION=s2'),
    ]);
});

test('a session forgotten lets go of the cookies its sign-in set', () => {
    const session = Session.signingIn(jar(), signIn());
    ran(session.signed(each('https://api.example/a')), 'X-Token', [
        answer(204, ['Set-Cookie', 'SESSION=s1; Path=/; Secure; HttpOnly']),
        answer(200),
    ]);
    expect(session.jar().len()).toBe(1);
    session.forget();
    expect(session.jar().isEmpty()).toBe(true);
});

test('a handed session forgotten leaves the jar as it is', () => {
    const session = Session.handed(jar(), 'X-Session-Id');
    ran(session.signed(each('https://api.example/a')), 'X-Session-Id', [
        answer(409, ['X-Session-Id', 'h1'], ['Set-Cookie', 'lang=nl']),
        answer(200),
    ]);
    session.forget();
    expect(session.isOpen()).toBe(false);
    expect(session.jar().len()).toBe(1);
});

test('a request refused once more after signing in again is the flow’s to read', () => {
    const session = Session.signingIn(jar(), signIn());
    const { sent, found } = ran(session.signed(each('https://api.example/a')), 'X-Token', [
        answer(204, ['Set-Cookie', 'SESSION=s1']),
        answer(401),
        answer(204, ['Set-Cookie', 'SESSION=s2']),
        answer(401),
    ]);
    expect([sent.length, found]).toEqual([4, [401]]);
});

test('a refused sign-in fails the flow with its status', () => {
    for (const status of [401, 403, 500, 302]) {
        const session = Session.signingIn(jar(), signIn());
        const { sent, failed } = ran(session.signed(each('https://api.example/a')), 'X-Token', [
            answer(status, ['Set-Cookie', 'SESSION=s1']),
        ]);
        expect(failed).toBeInstanceOf(SessionError);
        expect([failed?.kind, failed?.status, sent.length]).toEqual(['refused', status, 1]);
        expect(session.isOpen()).toBe(false);
    }
});

test('a sign-in that opens no session fails the flow', () => {
    for (const [headers, carried] of [
        [[], undefined],
        [[['Set-Cookie', 'SESSION=s1; Domain=elsewhere.example']], undefined],
        [[['Set-Cookie', 'SESSION=s1']], 'X-Token'],
    ] as const) {
        let session = Session.signingIn(jar(), signIn());
        if (carried !== undefined) {
            session = session.carriedIn(carried);
        }
        const { failed } = ran(session.signed(each('https://api.example/a')), 'X-Token', [
            answer(200, ...headers),
        ]);
        expect([failed?.kind, failed?.status]).toEqual(['unopened', 200]);
        expect(session.isOpen()).toBe(false);
    }
});

test('a session carried in a header is read from the sign-in’s answer', () => {
    const session = Session.signingIn(jar(), signIn()).carriedIn('X-Auth-Token');
    expect(
        ran(session.signed(each('https://api.example/a')), 'X-Auth-Token', [
            answer(200, ['X-Auth-Token', 't1'], ['Set-Cookie', 'lang=nl']),
            answer(401),
            answer(200, ['X-Auth-Token', 't2']),
            answer(200),
        ]),
    ).toEqual({
        sent: [
            line(LOGIN),
            line('GET https://api.example/a', 'lang=nl', 't1'),
            // A cookie the sign-in set beside its token is the session's, and goes with it.
            line(LOGIN),
            line('GET https://api.example/a', null, 't2'),
        ],
        found: [200],
    });
});

test('a session read from a body is written as its reader writes it', () => {
    const bearer = (response: HttpResponse): SecretText | undefined => {
        const { body } = response;
        return typeof body === 'string' && body.startsWith('token=')
            ? SecretText.of('Bearer ').andSecret(Secret.of(body.slice('token='.length)))
            : undefined;
    };
    const session = Session.signingIn(jar(), signIn()).readBy('Authorization', bearer);
    const flow = session.signed(each('https://api.example/a'));
    expect(seen(flow.start(), 'Authorization')[0]).toBe(LOGIN);
    const step = flow.answer({ status: 200, headers: [], body: 'token=t1' });
    if (step.act !== 'send') {
        throw new Error('the flow sends its request once signed in');
    }
    const token = headerIn(step.request, 'Authorization');
    expect(token?.expose()).toBe('Bearer t1');
    expect(`${JSON.stringify(step.request)}${inspect(step.request, { depth: 9 })}`).not.toContain(
        't1',
    );
    const refused = Session.signingIn(jar(), signIn()).readBy('Authorization', bearer);
    const { failed } = ran(refused.signed(each('https://api.example/a')), 'Authorization', [
        { status: 200, headers: [], body: 'no token' },
    ]);
    expect(failed?.kind).toBe('unopened');
});

test('a session handed by a refusal is kept and carried', () => {
    const session = Session.handed(jar(), 'X-Session-Id');
    expect(
        ran(
            session.signed(each('https://rpc.example/rpc', 'https://rpc.example/rpc')),
            'X-Session-Id',
            [
                answer(409, ['X-Session-Id', 'id1']),
                answer(200),
                answer(409, ['X-Session-Id', 'id2']),
                answer(200),
            ],
        ),
    ).toEqual({
        sent: [
            line('GET https://rpc.example/rpc'),
            line('GET https://rpc.example/rpc', null, 'id1'),
            line('GET https://rpc.example/rpc', null, 'id1'),
            line('GET https://rpc.example/rpc', null, 'id2'),
        ],
        found: [200, 200],
    });
    expect(session.isOpen()).toBe(true);
});

test('a refusal that hands no session fails the flow, and an empty id is one', () => {
    const session = Session.handed(jar(), 'X-Session-Id');
    const { sent, failed } = ran(session.signed(each('https://rpc.example/rpc')), 'X-Session-Id', [
        answer(409),
    ]);
    expect([failed?.kind, failed?.status, sent.length]).toEqual(['unopened', 409, 1]);
    expect(
        ran(session.signed(each('https://rpc.example/rpc')), 'X-Session-Id', [
            answer(409, ['X-Session-Id', '']),
            answer(200),
        ]).sent,
    ).toEqual([line('GET https://rpc.example/rpc'), line('GET https://rpc.example/rpc', null, '')]);
});

test('a session opened again by another flow is carried without opening it once more', () => {
    const session = Session.signingIn(jar(), signIn());
    const first = session.signed(each('https://api.example/a'));
    const second = session.signed(each('https://api.example/b'));
    first.start();
    expect(first.answer(answer(204, ['Set-Cookie', 'SESSION=s1'])).act).toBe('send');
    expect(seen(second.start(), '-')[1]).toBe('SESSION=s1');
    const signing = first.answer(answer(401));
    expect(signing.act === 'send' && seen(signing.request, '-')[0]).toBe(LOGIN);
    const again = first.answer(answer(204, ['Set-Cookie', 'SESSION=s2']));
    expect(again.act === 'send' && seen(again.request, '-')[1]).toBe('SESSION=s2');
    // The second was sent with the session the first's refusal spent: it is sent again with the one
    // opened since, and nothing signs in.
    const carried = second.answer(answer(401));
    expect(carried.act === 'send' && seen(carried.request, '-')).toEqual(
        line('GET https://api.example/b', 'SESSION=s2'),
    );
    expect(second.answer(answer(200))).toEqual({ act: 'done', found: [200] });
});

test('a session is taken for refused by the status it is told', () => {
    const session = Session.signingIn(jar(), signIn()).refusedWith(403);
    const once = ran(session.signed(each('https://api.example/a')), '-', [
        answer(204, ['Set-Cookie', 'SESSION=s1']),
        answer(401),
    ]);
    expect([once.sent.length, once.found]).toEqual([2, [401]]);
    const again = ran(session.signed(each('https://api.example/a')), '-', [
        answer(403),
        answer(204, ['Set-Cookie', 'SESSION=s2']),
        answer(200),
    ]);
    expect([again.sent.length, again.found]).toEqual([3, [200]]);
});

test('a session forgotten is signed in to before the next request', () => {
    const session = Session.signingIn(jar(), signIn());
    ran(session.signed(each('https://api.example/a')), '-', [
        answer(204, ['Set-Cookie', 'SESSION=s1']),
        answer(200),
    ]);
    session.forget();
    expect(session.isOpen()).toBe(false);
    const { sent } = ran(session.signed(each('https://api.example/a')), '-', [
        answer(204, ['Set-Cookie', 'SESSION=s2']),
        answer(200),
    ]);
    expect([sent[0], sent[1]?.[1]]).toEqual([line(LOGIN), 'SESSION=s2']);
    session.jar().clear();
    expect(session.jar().isEmpty()).toBe(true);
});

test('the jar’s cookies take the place of a cookie the request carried', () => {
    const carrying: Flow<undefined> = {
        start: () => replacing(get('https://api.example/a'), 'cookie', SecretText.of('mine=1')),
        answer: () => ({ act: 'done', found: undefined }),
    };
    const session = Session.handed(jar(), 'X-Session-Id');
    const flow = session.signed(carrying);
    expect(seen(flow.start(), '-')[1]).toBe('mine=1');
    const again = flow.answer(answer(409, ['X-Session-Id', 'id1'], ['Set-Cookie', 'kept=2']));
    if (again.act !== 'send') {
        throw new Error('sends again');
    }
    expect(seen(again.request, 'X-Session-Id')).toEqual(
        line('GET https://api.example/a', 'kept=2', 'id1'),
    );
    const cookies = again.request.headers.filter(([name]) => name.toLowerCase() === 'cookie');
    expect(cookies).toHaveLength(1);
});

test('an answer before any request is the flow’s', () => {
    const flow = Session.handed(jar(), 'X-Session-Id').signed(each('https://api.example/a'));
    expect(flow.answer(answer(409))).toEqual({ act: 'done', found: [409] });
});

test('a session shows no cookie and no token', () => {
    const session = Session.signingIn(jar(), signIn()).carriedIn('X-Auth-Token');
    const flow = session.signed(each('https://api.example/a'));
    flow.start();
    flow.answer(answer(200, ['X-Auth-Token', 't0ken'], ['Set-Cookie', 'SESSION=c00kie']));
    const shown = [inspect(session, { depth: 9 }), JSON.stringify(session), inspect(flow)].join('');
    for (const secret of ['t0ken', 'c00kie', 'hunter2']) {
        expect(shown).not.toContain(secret);
    }
});

test('a session shows how it is opened, what carries it, when it is refused and whether it is open', () => {
    const signing = Session.signingIn(jar(), signIn());
    expect(inspect(signing, { breakLength: Infinity })).toBe(
        "Session { opening: 'sign in', carried: 'cookies', refused: 401, open: false }",
    );
    const handed = Session.handed(jar(), 'X-Session-Id').refusedWith(419);
    expect(JSON.stringify(handed)).toBe(
        '{"opening":"handed","carried":"X-Session-Id","refused":419,"open":false}',
    );
});

test('a session error names its kind and status', () => {
    const refused = new SessionError('refused', 403);
    expect([refused.kind, refused.status, refused.name]).toEqual(['refused', 403, 'SessionError']);
    expect(refused.message).toBe('the service refused to sign in: it answered 403');
    expect(new SessionError('unopened', 200).message).toBe(
        'the service opened no session: it answered 200',
    );
    expect([SIGNED_OUT, HANDED]).toEqual([401, 409]);
});

test('a request sent again with the session another flow opened is the flow’s once refused again', () => {
    const session = Session.signingIn(jar(), signIn());
    const first = session.signed(each('https://api.example/a'));
    const second = session.signed(each('https://api.example/b'));
    first.start();
    first.answer(answer(204, ['Set-Cookie', 'SESSION=s1']));
    second.start();
    first.answer(answer(401));
    first.answer(answer(204, ['Set-Cookie', 'SESSION=s2']));
    second.answer(answer(401));
    expect(second.answer(answer(401))).toEqual({ act: 'done', found: [401] });
});

/** Each request `flow` sent, by its URL and the kind of refusal of the token it carries. */
function refusals<T>(
    flow: Flow<T>,
    answers: readonly HttpResponse[],
): (readonly [string, string | null])[] {
    return driven(flow, answers[Symbol.iterator]()).sent.map(
        (request) => [request.url.expose(), misdirected(request)?.kind ?? null] as const,
    );
}

function post(url: string): HttpRequest {
    return httpRequest({ method: 'POST', url: SecretText.of(url) });
}

test('a token goes to the host it was signed in at and no client sends it elsewhere', () => {
    const session = Session.signingIn(jar(), signIn()).carriedIn('X-Auth-Token');
    expect(
        refusals(
            session.signed(
                each('https://API.example/a', 'https://uploads.example/b', 'http://api.example/c'),
            ),
            [answer(200, ['X-Auth-Token', 't1']), answer(200), answer(200), answer(200)],
        ),
    ).toEqual([
        ['https://api.example/login', null],
        ['https://API.example/a', null],
        ['https://uploads.example/b', 'unlisted'],
        ['http://api.example/c', 'plain'],
    ]);
});

test('a token read over plain http goes over it', () => {
    const session = Session.signingIn(jar(), post('http://127.0.0.1:8080/login')).carriedIn(
        'X-Auth-Token',
    );
    expect(
        refusals(session.signed(each('http://127.0.0.1:8080/a', 'http://127.0.0.2:8080/a')), [
            answer(200, ['X-Auth-Token', 't1']),
            answer(200),
            answer(200),
        ]),
    ).toEqual([
        ['http://127.0.0.1:8080/login', null],
        ['http://127.0.0.1:8080/a', null],
        ['http://127.0.0.2:8080/a', 'unlisted'],
    ]);
});

test('a token goes to the hosts named in place of the sign-in’s', () => {
    const session = Session.signingIn(jar(), post('https://login.example/'))
        .carriedIn('X-Auth-Token')
        .forHosts(Bound.of(['api.example', 'uploads.example']));
    expect(
        refusals(
            session.signed(
                each(
                    'https://api.example/a',
                    'https://uploads.example/b',
                    'https://login.example/c',
                ),
            ),
            [answer(200, ['X-Auth-Token', 't1']), answer(200), answer(200), answer(200)],
        ),
    ).toEqual([
        ['https://login.example/', null],
        ['https://api.example/a', null],
        ['https://uploads.example/b', null],
        ['https://login.example/c', 'unlisted'],
    ]);
});

test('a handed token is taken from the host that first handed it alone', () => {
    const session = Session.handed(jar(), 'X-Session-Id');
    expect(
        ran(
            session.signed(each('https://rpc.example/rpc', 'https://other.example/rpc')),
            'X-Session-Id',
            [
                answer(409, ['X-Session-Id', 'id1']),
                answer(200),
                // Another host's refusal hands nothing: it is the flow's.
                answer(409, ['X-Session-Id', 'id2']),
            ],
        ),
    ).toEqual({
        sent: [
            line('GET https://rpc.example/rpc'),
            line('GET https://rpc.example/rpc', null, 'id1'),
            line('GET https://other.example/rpc', null, 'id1'),
        ],
        found: [200, 409],
    });
    // Forgotten, it is opened again by the host it was first handed by.
    session.forget();
    expect(
        ran(session.signed(each('https://other.example/rpc')), 'X-Session-Id', [
            answer(409, ['X-Session-Id', 'id3']),
        ]).found,
    ).toEqual([409]);
    expect(session.isOpen()).toBe(false);
    expect(
        refusals(session.signed(each('https://rpc.example/rpc', 'https://rpc.example/rpc')), [
            answer(409, ['X-Session-Id', 'id4']),
            answer(200),
            answer(200),
        ]),
    ).toEqual([
        ['https://rpc.example/rpc', null],
        ['https://rpc.example/rpc', null],
        ['https://rpc.example/rpc', null],
    ]);
    expect(session.isOpen()).toBe(true);
});

test('a session in cookies is signed in to again whatever host refuses it', () => {
    const session = Session.signingIn(jar(), signIn());
    const { sent, found } = ran(session.signed(each('https://other.example/a')), 'X-Token', [
        answer(204, ['Set-Cookie', 'SESSION=s1']),
        answer(401),
        answer(204, ['Set-Cookie', 'SESSION=s2']),
        answer(200),
    ]);
    expect([sent.length, found]).toEqual([4, [200]]);
});

test('a token from an answer with no host every reader finds opens nothing', () => {
    const session = Session.signingIn(jar(), post('https://a b/login')).carriedIn('X-Auth-Token');
    const { failed } = ran(session.signed(each('https://api.example/a')), 'X-Auth-Token', [
        answer(200, ['X-Auth-Token', 't1']),
    ]);
    expect([failed?.kind, failed?.status]).toEqual(['unopened', 200]);
});

test('a token from an answer of a host no binding holds opens nothing', () => {
    const session = Session.signingIn(jar(), post('https://a_b.example/login')).carriedIn(
        'X-Auth-Token',
    );
    const { failed } = ran(session.signed(each('https://api.example/a')), 'X-Auth-Token', [
        answer(200, ['X-Auth-Token', 't1']),
    ]);
    expect([failed?.kind, failed?.status]).toEqual(['unopened', 200]);
});
