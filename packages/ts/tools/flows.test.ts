// The helpers the tests of a flow share: they drive, ask and answer as their tests count on.
import { expect, test } from 'vitest';

import { type Flow, type HttpResponse, HttpError, httpRequest } from '../http/src/index.ts';
import { SecretText } from '../secret/src/index.ts';

import { Scripted, driven, each } from './flows.ts';

function answer(status: number): HttpResponse {
    return { status, headers: [], body: '' };
}

test('a flow is driven until it is done, it throws or it is answered no more', () => {
    const urls = ['https://a.example/1', 'https://a.example/2'];
    const answers = [answer(200), answer(201), answer(202)][Symbol.iterator]();
    const ran = driven(each(...urls), answers);
    expect(ran.sent.map((sent) => [sent.method, sent.url.expose()])).toEqual([
        ['GET', urls[0]],
        ['GET', urls[1]],
    ]);
    expect(ran.came).toEqual({ found: [200, 201] });
    // What is left is the next flow's.
    expect(driven(each('https://a.example/3'), answers).came).toEqual({ found: [202] });
    // A flow answered no more asks in vain.
    const short = driven(each(...urls), answers);
    expect([short.sent.length, short.came]).toEqual([1, undefined]);
    // A flow that throws stops there.
    const refusing: Flow<never> = {
        start: () => httpRequest({ method: 'GET', url: SecretText.of('https://a.example/') }),
        answer: () => {
            throw new Error('refused');
        },
    };
    const two = [answer(500), answer(500)][Symbol.iterator]();
    const failed = driven(refusing, two);
    expect([failed.sent.length, failed.came]).toEqual([1, { failed: new Error('refused') }]);
    expect(two.next().done).toBe(false);
});

test('each starts over, and asks for the empty URL where it has none', () => {
    const flow = each('https://a.example/1', 'https://a.example/2');
    expect(flow.start().url.expose()).toBe('https://a.example/1');
    flow.answer(answer(200));
    // Starting again starts over.
    flow.start();
    expect(flow.answer(answer(201))).toMatchObject({ act: 'send' });
    expect(flow.answer(answer(202))).toEqual({ act: 'done', found: [201, 202] });
    const none = each();
    expect(none.start().url.expose()).toBe('');
    expect(none.answer(answer(200))).toEqual({ act: 'done', found: [200] });
});

test('a scripted sender answers as it was told, in turn, and refuses what it was not', async () => {
    const asked = httpRequest({ method: 'POST', url: SecretText.of('https://a.example/') });
    const refused = new HttpError('refused', 'https://a.example/', 'the policy says no');
    const scripted = new Scripted(answer(200), refused);
    expect(() => {
        scripted.finish();
    }).toThrow('2 answers were never asked for');
    await expect(scripted.send(asked)).resolves.toEqual(answer(200));
    await expect(scripted.send(asked)).rejects.toBe(refused);
    scripted.finish();
    await expect(scripted.send(asked)).rejects.toThrow('a request nobody told an answer for: POST');
    expect(scripted.sent).toEqual([asked, asked, asked]);
});
