import { expect, test } from 'vitest';

import {
    Message,
    Said,
    Sentence,
    list,
    listed,
    nested,
    publicly,
    text,
} from '@nightworksio/lunarlight-said';

import {
    type Came,
    Problem,
    RFC_9457,
    Remedy,
    type State,
    Step,
    type Wire,
    codes,
    folded,
    respond,
} from '../src/index.ts';

const { ACME_E0001 } = codes('https://acme.example/errors', {
    ACME_E0001: { status: 502, title: 'Not sent', docs: 'Try again.' },
});

const aProblem = () => new Problem(ACME_E0001, 'It was not sent.', 'It is here.', 'Send it.');

const sentence = (id: string, english: string) => new Sentence(id, english);

const ofMessages = () =>
    Problem.saying(
        ACME_E0001,
        sentence('acme.what', 'It was not sent.'),
        sentence('acme.means', 'It is here.'),
        sentence('acme.todo', 'Send it.'),
    )
        .todoAt('/orders/7')
        .orTry(new Remedy(sentence('acme.call', 'Call.'), '/carrier'))
        .withSteps([
            new Step('charge', 'done'),
            new Step(sentence('acme.label', 'The label'), 'failed', {
                because: 'late',
                lasting: true,
            }),
        ]);

test('a problem says each thing to do, the most likely first', () => {
    const problem = aProblem().orTry(new Remedy('Call.', '/carrier')).orTry(new Remedy('Wait.'));
    expect(problem.remedies.map(({ action, place }) => [action, place])).toEqual([
        ['Send it.', undefined],
        ['Call.', '/carrier'],
        ['Wait.', undefined],
    ]);
    expect(aProblem().remedies).toHaveLength(1);
    const [first] = ofMessages().remedies;
    expect([first?.place, first?.said?.id]).toEqual(['/orders/7', 'acme.todo']);
    const secret = `token=${'hunter2'.repeat(4)}`;
    expect(new Remedy('a', secret).place).not.toContain('hunter2');
    expect(aProblem().todoAt(secret).remedies[0]?.place).not.toContain('hunter2');
});

test('a problem is for its reader to act on until it is said to stand elsewhere', () => {
    expect([aProblem().state, aProblem().inState('guided').state]).toEqual([
        'actionable',
        'guided',
    ]);
    expect(aProblem().orTry(new Remedy('a')).document()).not.toContain('"state"');
});

test('a problem holds what each step of the work came to', () => {
    const label = new Step('label', 'failed', { because: 'late' });
    const charge = new Step('charge', 'done', { lasting: true });
    const problem = aProblem()
        .withSteps([label])
        .withSteps(new Set([charge, label]));
    expect(problem.steps).toEqual([charge, label]);
    expect([label.lasting, charge.lasting, charge.because]).toEqual([false, true, undefined]);
    expect(aProblem().steps).toEqual([]);
});

test('a detail is marked where there is one and it was asked', () => {
    const detailed = aProblem().withDetail('timed out');
    const marked = detailed.markingDetail();
    expect([detailed, aProblem().markingDetail(), marked].map((one) => one.marksDetail)).toEqual([
        false,
        false,
        true,
    ]);
    expect(marked.toJSON().detail_withheld).toBe(true);
    expect(marked.document()).not.toContain('timed out');
});

test('what a problem says beyond its explanation stays with it', () => {
    const problem = ofMessages().inState('guided').markingDetail();
    const more = [
        problem.withDetail('d'),
        problem.withRetryAfter(1_000),
        problem.causedBy(aProblem()),
        problem.withMember('a', '1'),
    ];
    for (const one of more) {
        expect([one.state, one.remedies.length, one.steps.length]).toEqual(['guided', 2, 2]);
    }
    expect(more[0]?.marksDetail).toBe(true);
    expect(folded([problem, aProblem()])[0]?.problem).toBe(problem);
});

test('a remedy and a step that are messages say so in the document', () => {
    const document = ofMessages().document();
    expect(document).toContain(
        '"remedies":[{"action":"Send it.","place":"/orders/7","message":{"action":{"id":"acme.todo","arguments":{}}}},{"action":"Call.","place":"/carrier","message":{"action":{"id":"acme.call","arguments":{}}}}],"steps":[{"name":"charge","came":"done"},{"name":"The label","came":"failed","because":"late","lasting":true,"message":{"name":{"id":"acme.label","arguments":{}}}}],"message":{',
    );
    expect(ofMessages().toJSON()).toEqual(JSON.parse(document));
});

test('each remedy and each step is in the words of the whole', () => {
    const problem = ofMessages();
    const other = problem.translated(({ id }) => `<${id}>`);
    expect(other?.remedies.map(({ action, place, said }) => [action, place, said?.id])).toEqual([
        ['<acme.todo>', '/orders/7', 'acme.todo'],
        ['<acme.call>', '/carrier', 'acme.call'],
    ]);
    expect(
        other?.steps.map(({ name, because, lasting, said }) => [name, because, lasting, said?.id]),
    ).toEqual([
        ['charge', undefined, false, undefined],
        ['<acme.label>', 'late', true, 'acme.label'],
    ]);
    for (const missing of ['acme.call', 'acme.label']) {
        const most = ({ id }: Said) => (id === missing ? undefined : id);
        expect(problem.translated(most), missing).toBeUndefined();
    }
    const plain = ofMessages().orTry(new Remedy('Wait.'));
    expect(plain.translated(({ id }) => id)).toBeUndefined();
});

test('an action and a name are a text or a sentence, and no message a checker did not read', () => {
    const message = new Message('acme.path', '/run/order is gone');
    expect(() => {
        Reflect.construct(Remedy, [message]);
    }).toThrow(TypeError);
    expect(() => {
        Reflect.construct(Step, [message, 'done']);
    }).toThrow(TypeError);
});

test('an application answers in the form it chooses', async () => {
    const ours: Wire = {
        media: 'application/json',
        document: ({ what }) => JSON.stringify({ summary: what }),
    };
    const answer = respond(aProblem().withRetryAfter(1_000), undefined, ours);
    expect(answer.headers.get('content-type')).toBe('application/json');
    expect([answer.status, answer.headers.get('retry-after')]).toEqual([502, '1']);
    expect(await answer.json()).toEqual({ summary: 'It was not sent.' });
    expect(RFC_9457.document(aProblem())).toBe(aProblem().document());
    expect(RFC_9457.media).toBe('application/problem+json');
});

test('nothing is said of a place, a detail or a word that is empty', () => {
    const empty = aProblem().withDetail('').markingDetail().todoAt('');
    expect([empty.detail, empty.marksDetail]).toEqual([undefined, false]);
    expect(empty.document()).toBe(aProblem().document());
    expect(new Remedy('a', '').place).toBeUndefined();
    expect(new Step('a', 'done', { because: '' }).because).toBeUndefined();
});

test('a state and what a step came to are words there are, whoever hands them over', () => {
    expect(() => aProblem().inState('lost' as State)).toThrow(
        new TypeError(
            'there is no such state: it is one of actionable, guided, remediable, unknown, suppressed',
        ),
    );
    expect(() => new Step('a', 'gone' as Came)).toThrow(
        new TypeError(
            'there is no such word for what a step came to: it is one of done, skipped, failed, not_reached',
        ),
    );
});

test('a credential in a message is in no language', () => {
    const value = ['abcdef', '1234', '567890'].join('');
    const address = `https://ana:${value}@indexer.example/api`;
    const within = new Said('acme.inner', [publicly('address', text(address))]);
    const tried = ['https://one.example/a', address];
    for (const refused of [
        new Sentence('acme.text', `${address} refused`, [publicly('address', text(address))]),
        new Sentence('acme.list', `tried ${listed(tried)}`, [publicly('tried', list(tried))]),
        new Sentence('acme.nested', `not sent: ${address} refused`, [
            publicly('because', nested(within)),
        ]),
        new Sentence('acme.two', `worker refused: api_key=${value}`, [
            publicly('name', text('api_key')),
            publicly('value', text(value)),
        ]),
    ]) {
        const problem = Problem.saying(ACME_E0001, refused, refused, refused)
            .orTry(new Remedy(refused))
            .withSteps([new Step(refused, 'failed')])
            .withDetail(refused)
            .causedBy(Problem.saying(ACME_E0001, refused, refused, refused));
        const dutch = problem.translated((said) => `in het Nederlands: ${JSON.stringify(said)}`);
        expect(dutch?.what).toMatch(/^in het Nederlands: /);
        for (const told of [problem, dutch]) {
            const shown = [told?.document(), told?.detail, JSON.stringify(told?.detailSaid)];
            expect(shown.join(' ')).not.toContain(value);
            expect(shown.join(' ')).toContain(refused.said.id);
        }
    }
});
