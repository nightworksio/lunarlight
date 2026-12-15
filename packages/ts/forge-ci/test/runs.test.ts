import { describe, expect, test } from 'vitest';

import { driven } from '../../tools/flows.ts';
import { Api, Cursor, type Flow, type HttpResponse } from '@nightworksio/lunarlight-forge';

import { JobQuery, jobs, tasks } from '../src/index.ts';

/** What `flow` finds of the one answer whose body is `body` written as JSON. */
function found<T>(flow: Flow<T>, body: unknown): T {
    const answer: HttpResponse = { status: 200, headers: [], body: JSON.stringify(body) };
    const came = driven(flow, [answer][Symbol.iterator]()).came;
    if (came === undefined || !('found' in came)) {
        throw new Error('the flow finds nothing of its answer');
    }
    return came.found;
}

describe("a run's jobs", () => {
    test('name no run or commit where GitLab names no pipeline, and those that failed are kept', () => {
        const listing = jobs(Api.gitlab().repository('acme/app'), 4, new JobQuery().failed());
        const read = found(listing, [
            { id: 1, name: 'lint', status: 'running' },
            { id: 2, name: 'test', status: 'failed' },
        ]);
        const job = read?.items().map((one) => [one.id(), one.run(), one.sha(), one.state()]);
        expect(job).toEqual([[2, undefined, undefined, 'failed']]);
    });

    test('say their status on GitHub where they are not done, as they have no conclusion', () => {
        const listing = jobs(Api.github().repository('acme/app'), 4);
        const read = found(listing, { jobs: [{ id: 1, name: 'test', status: 'in_progress' }] });
        expect(read?.items().map((one) => [one.said(), one.state()])).toEqual([
            ['in_progress', 'pending'],
        ]);
    });
});

test('a task that names no time is polled by its id alone', () => {
    const poll = tasks(Api.codeberg().repository('acme/app')).readBack(new Cursor(), 1);
    const read = found(poll, { workflow_runs: [{ id: 9, status: 'running' }] });
    expect(read?.items().map((one) => one.id())).toEqual([9]);
    expect(read?.cursor().seen).toEqual(['9']);
});
