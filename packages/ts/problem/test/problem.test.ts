import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Message, Sentence, privately, publicly, text } from '@nightworksio/lunarlight-said';

import * as messages from '../src/messages.ts';
import {
    type Explain,
    MemberError,
    PROBLEM,
    Problem,
    codes,
    folded,
    respond,
} from '../src/index.ts';

const { ACME_E0001, LATE } = codes('https://acme.example/errors', {
    ACME_E0001: {
        status: 409,
        title: 'The order has already shipped',
        docs: 'Return it instead.',
    },
    LATE: { status: 504, title: 'Late', docs: 'Wait.', severity: 'critical', exit: 4 },
});

const aProblem = () =>
    new Problem(
        ACME_E0001,
        'Order 7 shipped this morning.',
        'It can no longer be changed.',
        'Return it when it arrives.',
    );

test('a problem carries its code and its three explanations', () => {
    const problem = aProblem();
    expect(problem.code).toBe(ACME_E0001);
    expect([problem.what, problem.means, problem.todo]).toEqual([
        'Order 7 shipped this morning.',
        'It can no longer be changed.',
        'Return it when it arrives.',
    ]);
    expect(problem.detail).toBeUndefined();
    expect(problem.status).toBe(409);
    expect(problem.toString()).toBe('ACME_E0001: Order 7 shipped this morning.');
    expect(problem).toBeInstanceOf(Error);
    expect(problem.name).toBe('Problem');
});

test('each of the three texts has its credential withheld', () => {
    const said = 'the relay answered: Authorization: Bearer hunter2-hunter2';
    const problem = new Problem(ACME_E0001, said, said, said);
    for (const text of [problem.what, problem.means, problem.todo]) {
        expect(text).not.toContain('hunter2');
        expect(text.startsWith('the relay answered: ')).toBe(true);
    }
    expect(problem.message).not.toContain('hunter2');
    expect(problem.toString()).not.toContain('hunter2');
    expect(JSON.stringify(problem)).not.toContain('hunter2');
});

test('a problem is written as a problem document, without its detail', () => {
    const problem = aProblem().withDetail('carrier answered 200');
    expect(problem.detail).toBe('carrier answered 200');
    expect(JSON.parse(JSON.stringify(problem))).toStrictEqual({
        type: 'https://acme.example/errors#acme_e0001',
        title: 'The order has already shipped',
        status: 409,
        detail: 'Order 7 shipped this morning.',
        code: 'ACME_E0001',
        means: 'It can no longer be changed.',
        todo: 'Return it when it arrives.',
        severity: 'error',
    });
});

test('a problem writes its document as text, its members in their order', () => {
    const problem = aProblem()
        .withDetail('carrier answered 200')
        .causedBy(new Problem(LATE, 'Late "now".\n\u0001', 'm', 't').withRetryAfter(1_500));
    expect(problem.document()).toBe(
        '{"type":"https://acme.example/errors#acme_e0001",' +
            '"title":"The order has already shipped","status":409,' +
            '"detail":"Order 7 shipped this morning.","code":"ACME_E0001",' +
            '"means":"It can no longer be changed.","todo":"Return it when it arrives.",' +
            '"severity":"error","cause":{"type":"https://acme.example/errors#late",' +
            '"title":"Late","status":504,"detail":"Late \\"now\\".\\n\\u0001","code":"LATE",' +
            '"means":"m","todo":"t","severity":"critical","retry_after":2}}',
    );
});

test('a problem reads its severity and its exit code from its code', () => {
    expect([aProblem().severity, aProblem().exit]).toEqual(['error', 1]);
    const late = new Problem(LATE, 'a', 'b', 'c');
    expect([late.severity, late.exit]).toEqual(['critical', 4]);
});

test('a wait is kept in whole seconds, rounded up, and said as Retry-After', () => {
    expect(aProblem().retryAfter).toBeUndefined();
    for (const [milliseconds, seconds] of [
        [0, 0],
        [1, 1],
        [999, 1],
        [1000, 1],
        [30_001, 31],
        [60_000, 60],
    ]) {
        expect(aProblem().withRetryAfter(Number(milliseconds)).retryAfter).toBe(seconds);
    }
    const waiting = aProblem().withRetryAfter(30_001);
    expect(waiting.toJSON().retry_after).toBe(31);
    expect(respond(waiting).headers.get('retry-after')).toBe('31');
    expect(respond(waiting, { 'retry-after': '5' }).headers.get('retry-after')).toBe('31');
    for (const wait of [-1, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => aProblem().withRetryAfter(wait)).toThrow(
            new TypeError(`a wait of ${String(wait)} ms is no wait`),
        );
    }
});

test('a cause is its own document, and the error cause', () => {
    const root = new Problem(LATE, 'The carrier did not answer.', 'm', 't').withRetryAfter(60_000);
    const problem = aProblem().causedBy(root);
    expect(problem.cause).toBe(root);
    expect(aProblem().cause).toBeUndefined();
    expect('cause' in aProblem()).toBe(false);
    expect(problem.toJSON().cause).toEqual(root.toJSON());
    expect(problem.toJSON().cause?.retry_after).toBe(60);
    expect(problem.toJSON()).not.toHaveProperty('retry_after');
    expect(aProblem().toJSON()).not.toHaveProperty('cause');
});

test('what a problem carries is kept as it is made again', () => {
    const value = ['abc', '123'].join('');
    const cause = new Problem(LATE, 'a', 'b', 'c');
    const problem = aProblem()
        .withDetail(`TOKEN=${value}`)
        .withRetryAfter(1500)
        .causedBy(cause)
        .withDetail('again');
    expect([problem.detail, problem.retryAfter, problem.cause]).toEqual(['again', 2, cause]);
    const kept = aProblem().withDetail(`TOKEN=${value}`).causedBy(cause).withRetryAfter(0);
    expect([kept.detail, kept.retryAfter, kept.cause]).toEqual(['TOKEN= [REDACTED]', 0, cause]);
});

test('the same problem is said once, with how many times it came', () => {
    const other = new Problem(ACME_E0001, 'Order 8 shipped.', 'm', 't');
    const said = folded([
        aProblem(),
        other,
        aProblem().withDetail('later'),
        new Problem(ACME_E0001, 'Order 7 shipped this morning.', 'x', 'y'),
    ]);
    expect(said.map(({ problem, times }) => [problem.what, times])).toEqual([
        ['Order 7 shipped this morning.', 3],
        ['Order 8 shipped.', 1],
    ]);
    expect(said.map((one) => one.timesSaid()?.english)).toEqual([
        'this happened 3 times',
        undefined,
    ]);
    expect(said[0]?.problem.detail).toBeUndefined();
    expect(folded([])).toEqual([]);
});

test('a credential in a service message never reaches the problem', () => {
    const value = ['abc', '123'].join('');
    const problem = aProblem().withDetail(
        `could not apply:\n  ACME_API_KEY: ${value}\n  retries: 3`,
    );
    expect(problem.detail).toBe('could not apply:\n  ACME_API_KEY: [REDACTED]\n  retries: 3');
    expect(inspect(problem, { showHidden: true, depth: 9 })).not.toContain(value);
    expect(new Problem(ACME_E0001, 'a', 'b', 'c', `TOKEN=${value}`).detail).toBe(
        'TOKEN= [REDACTED]',
    );
});

test('detail that carries no credential is untouched', () => {
    const said = 'connection refused (os error 61)';
    expect(aProblem().withDetail(said).detail).toBe(said);
});

test('a request is answered with the problem, its status and its media type', async () => {
    const answer = respond(aProblem(), { 'content-type': 'text/plain', 'retry-after': '5' });
    expect(answer.status).toBe(409);
    expect(answer.headers.get('content-type')).toBe(PROBLEM);
    expect(answer.headers.get('retry-after')).toBe('5');
    expect(await answer.json()).toMatchObject({ code: 'ACME_E0001', status: 409 });
    expect(respond(aProblem()).headers.get('content-type')).toBe('application/problem+json');
});

test('a typed error becomes a problem under the code it is given', () => {
    const shipped: Explain = { explain: (code) => new Problem(code, 'what', 'means', 'todo') };
    const problem = shipped.explain(ACME_E0001);
    expect(problem.code).toBe(ACME_E0001);
    expect(problem.what).toBe('what');
});

/** A problem whose sentences are messages, the first with an argument. */
const ofMessages = () =>
    Problem.saying(
        ACME_E0001,
        new Sentence('acme.shipped.what', 'Order 7 shipped.', [publicly('order', text('7'))]),
        new Sentence('acme.shipped.means', 'It cannot be changed.'),
        new Sentence('acme.shipped.todo', 'Return it.'),
    );

test('a message that is no sentence makes no problem', () => {
    const plain = new Sentence('acme.plain', 'Return it.');
    const message = new Message('acme.what', 'The file /run is gone.', [
        privately('path', text('/run')),
    ]);
    for (const three of [
        [message, plain, plain],
        [plain, message, plain],
        [plain, plain, message],
    ]) {
        expect(() => {
            Reflect.apply(Problem.saying.bind(Problem), undefined, [ACME_E0001, ...three]);
        }).toThrow(TypeError);
    }
});

test('a problem of messages says their English and keeps what they say', () => {
    const problem = ofMessages();
    expect([problem.what, problem.means, problem.todo]).toEqual([
        'Order 7 shipped.',
        'It cannot be changed.',
        'Return it.',
    ]);
    expect([problem.said?.what.id, problem.said?.means.id, problem.said?.todo.id]).toEqual([
        'acme.shipped.what',
        'acme.shipped.means',
        'acme.shipped.todo',
    ]);
    expect(aProblem().said).toBeUndefined();
});

test('what a problem says is in its document between its wait and its cause', () => {
    const problem = ofMessages()
        .withDetail('carrier answered 200')
        .withMember('cut', 'false')
        .withRetryAfter(2_000)
        .causedBy(aProblem());
    const said =
        '"retry_after":2,"message":{' +
        '"detail":{"id":"acme.shipped.what","arguments":{"order":"7"}},' +
        '"means":{"id":"acme.shipped.means","arguments":{}},' +
        '"todo":{"id":"acme.shipped.todo","arguments":{}}},"cause":{';
    expect(problem.document()).toContain(said);
    expect(problem.document().endsWith('},"cut":false}')).toBe(true);
    expect(problem.toJSON().message?.means).toEqual({ id: 'acme.shipped.means', arguments: {} });
    expect(aProblem().toJSON().message).toBeUndefined();
});

// Once is never said, and is written as English has it all the same.
test('a count is in the singular for one', () => {
    expect([1, 2, 1000].map((times) => messages.foldedTimes(times).english)).toEqual([
        'this happened 1 time',
        'this happened 2 times',
        'this happened 1000 times',
    ]);
});

test('a refusal of a member says its message in no language too', () => {
    const refused = () => aProblem().withMember('type', '1');
    expect(refused).toThrow(MemberError);
    const { said } = new MemberError('reserved');
    expect(JSON.stringify(said)).toBe('{"id":"problem.member.reserved","arguments":{}}');
});

test('a detail that is a message keeps what it says and is in no document', () => {
    const detail = new Message('acme.carrier', 'the carrier said no', [
        privately('said', text('no')),
    ]);
    const problem = aProblem().withDetail(detail).withRetryAfter(1_000);
    expect([problem.detail, problem.detailSaid?.id]).toEqual([
        'the carrier said no',
        'acme.carrier',
    ]);
    expect(problem.document()).toBe(aProblem().withRetryAfter(1_000).document());
    expect(problem.withDetail('other').detailSaid).toBeUndefined();
    expect(aProblem().detailSaid).toBeUndefined();
});

test('a problem is put into other words whole or not at all', () => {
    const say = ({ id }: { id: string }) => `<${id}>`;
    const problem = ofMessages()
        .withDetail('carrier')
        .withMember('cut', 'false')
        .withRetryAfter(2_000);
    const other = problem.translated(say);
    expect([other?.what, other?.means, other?.todo]).toEqual([
        '<acme.shipped.what>',
        '<acme.shipped.means>',
        '<acme.shipped.todo>',
    ]);
    expect([other?.detail, other?.retryAfter, other?.said, other?.members]).toEqual([
        'carrier',
        2,
        problem.said,
        [['cut', 'false']],
    ]);
    for (const missing of ['acme.shipped.what', 'acme.shipped.means', 'acme.shipped.todo']) {
        expect(problem.translated(({ id }) => (id === missing ? undefined : id))).toBeUndefined();
    }
    expect(aProblem().translated(say)).toBeUndefined();
});

test('a problem is told with what led to it or not at all', () => {
    const say = ({ id }: { id: string }) => `<${id}>`;
    const both = ofMessages().causedBy(ofMessages()).translated(say);
    expect(both?.cause?.what).toBe('<acme.shipped.what>');
    expect(ofMessages().causedBy(aProblem()).translated(say)).toBeUndefined();
});

test('a title is told where its code names its message', () => {
    const { TITLED } = codes('https://acme.example/errors', {
        TITLED: {
            status: 409,
            title: 'Shipped',
            titleId: 'acme.title.shipped',
            docs: 'Return it.',
        },
    });
    const plain = new Sentence('acme.a', 'a');
    const titled = () => Problem.saying(TITLED, plain, plain, plain);
    const say = ({ id }: { id: string }) => `<${id}>`;
    const told = titled().translated(say);
    expect([titled().title, told?.title]).toEqual(['Shipped', '<acme.title.shipped>']);
    expect(told?.withRetryAfter(1).withDetail('d').title).toBe('<acme.title.shipped>');
    expect(told?.toJSON().title).toBe('<acme.title.shipped>');
    expect(told?.toJSON().message?.title).toEqual({ id: 'acme.title.shipped', arguments: {} });
    const most = ({ id }: { id: string }) => (id === 'acme.title.shipped' ? undefined : id);
    expect(titled().translated(most)).toBeUndefined();
    expect(
        [
            titled(),
            ofMessages(),
            new Problem(TITLED, 'a', 'b', 'c'),
            titled().causedBy(titled()),
            titled().causedBy(ofMessages()),
        ].map((problem) => problem.isToldWhole),
    ).toEqual([true, false, false, true, false]);
});
