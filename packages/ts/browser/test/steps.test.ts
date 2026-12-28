// What a plan says of the steps before its pages and of the marked texts on them.
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { type Options, Plan, Step } from '../src/index.ts';
import { refused } from './refused.ts';

describe('what is done before the pages', () => {
    const one = ['https://a.example/'];
    const go = Step.go('https://a.example/in?token=t-1');
    const word = Step.fill('#word', Secret.of('hunter2'));

    test('is a step that shows no value and no query', () => {
        const steps = [
            go,
            word,
            Step.click('b'),
            Step.waitFor('h1'),
            Step.waitAt('https://a.example/?token=t-1'),
        ];
        const shown = JSON.stringify(steps);
        expect(shown).toContain('#word');
        expect(shown).not.toContain('hunter2');
        expect(shown).not.toContain('t-1');
        expect(steps.map((step) => step.does.name)).toEqual([
            'go',
            'fill',
            'click',
            'wait',
            'address',
        ]);
    });

    test('is taken as a list of the plan’s own, of no more than a run takes', () => {
        const steps = [go];
        const plan = new Plan(one, { steps });
        steps.push(word);
        expect(plan.steps).toHaveLength(1);
        expect(new Plan(one).steps).toEqual([]);
        const many = (count: number) => Array.from({ length: count }, () => go);
        expect(new Plan(one, { steps: many(64) }).steps).toHaveLength(64);
        expect(refused(() => new Plan(one, { steps: many(65) }))).toEqual(['bad_steps', undefined]);
        expect(Step.click('a'.repeat(1024)).does.name).toBe('click');
    });

    test('fills a value that is bound to its hosts in on those alone', () => {
        const bound = Step.fill('#word', Secret.of('hunter2').onlyTo(['id.example']));
        const plan = (...before: Step[]) =>
            new Plan(one, { steps: [...before, Step.click('a'), bound, Step.waitFor('h1')] });
        const there = Step.waitAt('https://id.example/in');
        expect(plan(go, there).steps).toHaveLength(5);
        expect(refused(() => plan(go))).toEqual(['misdirected', undefined]);
        expect(refused(() => plan(Step.go('http://id.example/')))[0]).toBe('misdirected');
    });
});

describe('the marked texts of a plan', () => {
    const texts = (given: Options['texts']) =>
        new Plan(['https://a.example/'], { texts: given }).texts;

    test('are looked for where it says so, within the bounds of a margin', () => {
        expect(texts(undefined)).toBeUndefined();
        expect(texts({})).toEqual({ margin: 48, most: 256 });
        expect(texts({ margin: 0, most: 9 })).toEqual({ margin: 0, most: 9 });
        expect(texts({ margin: 1024 })?.margin).toBe(1024);
        for (const margin of [-1, 1.5, 1025]) {
            expect(refused(() => texts({ margin }))).toEqual(['bad_margin', undefined]);
        }
    });
});
