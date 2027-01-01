import { inspect } from 'node:util';

import {
    Api,
    ForgeError,
    type HttpResponse,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import { driven } from '../../tools/flows.ts';
import { MOST_WRITTEN, type Wanted, WriteError, type Writing, writeFiles } from '../src/index.ts';

const BASE = 'https://gitlab.com/api/v4/projects/a%2Fb';

function lab(): Repository {
    return Api.gitlab().repository('a/b');
}

function response(status: number, body: string): HttpResponse {
    return { status, headers: [], body };
}

/** GitLab's answer of a file that holds `text`, last changed by `commit`. */
function held(text: string, commit: string): HttpResponse {
    const file = {
        blob_id: 'b',
        last_commit_id: commit,
        size: text.length,
        encoding: 'base64',
        content: btoa(text),
    };
    return response(200, JSON.stringify(file));
}

const ABSENT = response(404, '');

function made(commit: string): HttpResponse {
    return response(201, JSON.stringify({ id: commit }));
}

const hold = (text: string): Wanted => ({ want: 'hold', bytes: new TextEncoder().encode(text) });

/** Each request `flow` asks for over `answers`, as its URL and its body, and what it found or threw. */
function ran(flow: Writing, answers: HttpResponse[]) {
    const { sent, came } = driven(flow, answers.values());
    const asked = sent.map((request) => {
        const body = exposedBody(request);
        const text =
            typeof body === 'string' ? body : new TextDecoder().decode(body ?? new Uint8Array());
        return [request.url.expose(), text === '' ? null : (JSON.parse(text) as unknown)] as const;
    });
    const found = came !== undefined && 'found' in came ? came.found : undefined;
    const failed = came !== undefined && 'failed' in came ? came.failed : undefined;
    return { asked, found, failed: failed as WriteError | undefined };
}

/** `count` paths, each a file that is not there. */
function fresh(count: number): [string[], HttpResponse[]] {
    const paths = Array.from({ length: count }, (_, at) => `f${at}`);
    return [paths, paths.map(() => ABSENT)];
}

describe('a set of files written', () => {
    test('reads and asks of each in order, and commits those that change as one commit', () => {
        const handed: [string, string | undefined][] = [];
        const wanted = (path: string, bytes: Uint8Array | undefined): Wanted => {
            handed.push([path, bytes === undefined ? undefined : new TextDecoder().decode(bytes)]);
            switch (path) {
                case 'same':
                    return hold('1');
                case 'dir/changed':
                    return hold('3');
                case 'made':
                    return hold('');
                case 'removed':
                case 'never':
                    return { want: 'remove' };
                default:
                    return { want: 'leave' };
            }
        };
        const paths = ['same', 'dir/changed', 'made', 'removed', 'never', 'left', 'unmade'];
        const { asked, found } = ran(writeFiles(lab(), 'state', paths, 'Sync', wanted), [
            held('1', 'r1'),
            held('2', 'r2'),
            ABSENT,
            held('4', 'r4'),
            ABSENT,
            held('6', 'r6'),
            ABSENT,
            made('c1'),
        ]);
        expect(found).toEqual(['c1']);
        const read = (path: string) => [`${BASE}/repository/files/${path}?ref=state`, null];
        expect(asked).toEqual([
            ...['same', 'dir%2Fchanged', 'made', 'removed', 'never', 'left', 'unmade'].map(read),
            [
                `${BASE}/repository/commits`,
                {
                    branch: 'state',
                    commit_message: 'Sync',
                    actions: [
                        {
                            action: 'update',
                            file_path: 'dir/changed',
                            content: 'Mw==',
                            encoding: 'base64',
                            last_commit_id: 'r2',
                        },
                        { action: 'create', file_path: 'made', content: '', encoding: 'base64' },
                        { action: 'delete', file_path: 'removed', last_commit_id: 'r4' },
                    ],
                },
            ],
        ]);
        expect(handed).toEqual([
            ['same', '1'],
            ['dir/changed', '2'],
            ['made', undefined],
            ['removed', '4'],
            ['never', undefined],
            ['left', '6'],
            ['unmade', undefined],
        ]);
    });

    test('makes no commit where nothing changes', () => {
        const wanted = (_: string, bytes: Uint8Array | undefined): Wanted =>
            bytes === undefined ? { want: 'remove' } : { want: 'hold', bytes };
        const flow = writeFiles(lab(), 'state', ['a', 'b'], 'Sync', wanted);
        const { asked, found } = ran(flow, [held('1', 'r1'), ABSENT]);
        expect(found).toEqual([]);
        expect(asked).toHaveLength(2);
    });

    test('a file of another length or another byte changes', () => {
        const flow = writeFiles(lab(), 'state', ['a', 'b', 'c'], 'Sync', () => hold('12'));
        const { asked } = ran(flow, [
            held('1', 'r1'),
            held('13', 'r2'),
            held('12', 'r3'),
            made('c1'),
        ]);
        const commit = asked[3]?.[1] as { actions: { file_path: string }[] };
        expect(commit.actions.map((action) => action.file_path)).toEqual(['a', 'b']);
    });

    test('stops before anything is written where the function throws', () => {
        const why = new Error('no template');
        const wanted = (path: string): Wanted => {
            if (path === 'b') {
                throw why;
            }
            return hold('new');
        };
        const flow = writeFiles(lab(), 'state', ['a', 'b', 'c'], 'Sync', wanted);
        const { asked, failed } = ran(flow, [ABSENT, ABSENT, ABSENT, made('c1')]);
        expect(failed).toBeInstanceOf(WriteError);
        expect([failed?.kind, failed?.path, failed?.commits, failed?.cause]).toEqual([
            'wanted',
            'b',
            [],
            why,
        ]);
        expect(failed?.message).toBe('what `b` should hold was not told');
        expect(failed?.name).toBe('WriteError');
        expect(asked).toHaveLength(2);
    });

    test('as many files as a commit takes are one commit with the message alone', () => {
        const [paths, answers] = fresh(100);
        const flow = writeFiles(lab(), 'state', paths, 'Sync', () => hold('x'));
        const { asked, found } = ran(flow, [...answers, made('c1')]);
        expect(found).toEqual(['c1']);
        expect(asked).toHaveLength(101);
        const commit = asked[100]?.[1] as { commit_message: string; actions: unknown[] };
        expect([commit.commit_message, commit.actions.length]).toEqual(['Sync', 100]);
    });

    test('one file more is a second commit, and each says which it is', () => {
        const [paths, answers] = fresh(101);
        const flow = writeFiles(lab(), 'state', paths, 'Sync', () => hold('x'));
        const all = [...answers, made('c1'), made('c2')];
        const { asked, found } = ran(flow, all);
        expect(found).toEqual(['c1', 'c2']);
        const [first, second] = [asked[101]?.[1], asked[102]?.[1]] as {
            commit_message: string;
            actions: { file_path: string }[];
        }[];
        expect([first?.commit_message, first?.actions.length]).toEqual(['Sync (1/2)', 100]);
        expect(first?.actions[0]?.file_path).toBe('f0');
        expect(second).toEqual({
            branch: 'state',
            commit_message: 'Sync (2/2)',
            actions: [{ action: 'create', file_path: 'f100', content: 'eA==', encoding: 'base64' }],
        });
        // Started again, it reads and writes all of it again.
        const again = ran(flow, all);
        expect(again.found).toEqual(['c1', 'c2']);
        expect(again.asked).toEqual(asked);
    });

    test('a commit refused names the commits made before it, and the one file it wrote', () => {
        const [paths, answers] = fresh(101);
        const flow = writeFiles(lab(), 'state', paths, 'Sync', () => hold('x'));
        const refusal = response(400, '{"message":"A file with this name already exists"}');
        const { failed } = ran(flow, [...answers, made('c1'), refusal]);
        expect([failed?.kind, failed?.path, failed?.commits]).toEqual(['conflict', 'f100', ['c1']]);
        expect(failed?.cause).toBeInstanceOf(ForgeError);
        expect(failed?.message.endsWith(', after 1 commits were made')).toBe(true);
    });

    test('a conflict of several files names none the forge did not, and no other refusal one', () => {
        const conflict = response(400, '{"message":"changed since you started editing it"}');
        const two = writeFiles(lab(), 'state', ['a', 'b'], 'Sync', () => hold('x'));
        const several = ran(two, [ABSENT, held('1', 'r1'), conflict]).failed;
        expect([several?.kind, several?.path, several?.commits]).toEqual([
            'conflict',
            undefined,
            [],
        ]);
        const one = () => writeFiles(lab(), 'state', ['a'], 'Sync', () => hold('x'));
        const forbidden = ran(one(), [ABSENT, response(403, '{"message":"403 Forbidden"}')]).failed;
        expect([forbidden?.kind, forbidden?.path]).toEqual(['forbidden', undefined]);
        expect(ran(one(), [ABSENT, conflict]).failed?.path).toBe('a');
    });

    test('a read refused stops the set', () => {
        const flow = writeFiles(lab(), 'state', ['a', 'b'], 'Sync', () => hold('x'));
        const { asked, failed } = ran(flow, [ABSENT, response(500, '')]);
        expect(failed).toBeInstanceOf(WriteError);
        expect([failed?.kind === 'wanted', failed?.commits]).toEqual([false, []]);
        expect(asked).toHaveLength(2);
    });

    test('where nothing answers, the commits made before are named', async () => {
        const [paths] = fresh(101);
        const flow = writeFiles(lab(), 'state', paths, 'Sync', () => hold('x'));
        let sent = 0;
        const hung = new Error('hung up');
        const failed = await flow
            .run(() => {
                sent += 1;
                if (sent <= 101) {
                    return Promise.resolve(ABSENT);
                }
                return sent === 102 ? Promise.resolve(made('c1')) : Promise.reject(hung);
            })
            .catch((error: unknown) => error);
        expect(failed).toBeInstanceOf(WriteError);
        const error = failed as WriteError;
        expect([error.kind, error.path, error.commits]).toEqual(['unanswered', undefined, ['c1']]);
        expect(error.cause).toBeDefined();
        const answers = [ABSENT, made('c2')];
        const one = writeFiles(lab(), 'state', ['a'], 'Sync', () => hold('x'));
        expect(await one.run(() => Promise.resolve(answers.shift() ?? ABSENT))).toEqual(['c2']);
        // What the flow itself refused with is thrown as it is.
        const untold = writeFiles(lab(), 'state', ['a'], 'Sync', () => {
            throw hung;
        });
        const refused = await untold
            .run(() => Promise.resolve(ABSENT))
            .catch((thrown: unknown) => thrown);
        expect(refused).toBeInstanceOf(WriteError);
        expect([(refused as WriteError).kind, (refused as WriteError).cause]).toEqual([
            'wanted',
            hung,
        ]);
    });

    test('is refused before anything is read where no forge is asked for it', () => {
        const refused = (branch: string, paths: string[], message: string) => {
            try {
                writeFiles(lab(), branch, paths, message, () => hold('x'));
            } catch (error) {
                return error instanceof ForgeError ? error.kind : 'another';
            }
            return 'made';
        };
        expect(refused('state', [], 'Sync')).toBe('empty');
        expect(refused('state', ['a'], ' \n')).toBe('empty');
        expect(refused('', ['../a'], ' ')).toBe('empty');
        expect(refused('state', ['a', 'b', 'a'], 'Sync')).toBe('too_many');
        expect(refused('state', ['a', '../b'], 'Sync')).toBe('bad_path');
        expect(refused('', ['a'], 'Sync')).toBe('bad_name');
        // A branch no commit is written on is refused before a file is read, and any other name
        // that holds a dot is taken.
        expect(refused('.', ['a'], 'Sync')).toBe('bad_name');
        expect(refused('..', ['a'], 'Sync')).toBe('bad_name');
        expect(refused('..', [], 'Sync')).toBe('bad_name');
        for (const name of ['...', '.a', 'a.', 'a..b']) {
            const first = writeFiles(lab(), name, ['a'], 'Sync', () => hold('x')).start();
            expect(first.url.expose()).toBe(`${BASE}/repository/files/a?ref=${name}`);
        }
        const [paths] = fresh(MOST_WRITTEN + 1);
        expect(refused('state', paths, 'Sync')).toBe('too_many');
        expect(refused('state', paths.slice(0, MOST_WRITTEN), 'Sync')).toBe('made');
    });

    test('shows nothing of what a file comes to hold', () => {
        const flow = writeFiles(lab(), 'state', ['a'], 'Sync', () => hold('hunter2'));
        flow.start();
        flow.answer(ABSENT);
        expect(inspect(flow)).not.toContain('hunter2');
    });
});

describe('why a set of files was not written', () => {
    test('is the refusal it came from, or that nothing answered where that is none', () => {
        const cause = new ForgeError('conflict', { status: 409, answered: 'the forge said no' });
        const refused = new WriteError('conflict', 'a', ['c1'], cause);
        expect(refused.message).toBe(`${cause.message}, after 1 commits were made`);
        expect(refused.said.id).toBe('forge.write.refused');
        expect(JSON.stringify(refused.said)).toContain(JSON.stringify(cause.said));
        expect(JSON.stringify(refused.said)).not.toContain('the forge said no');
        const hung = new WriteError('unanswered', undefined, [], new Error('hung up'));
        expect(hung.message).toBe('nothing answered, after 0 commits were made');
        expect(hung.cause).toEqual(new Error('hung up'));
        expect(new WriteError('wanted', undefined, [], cause).message).toBe(
            'what `` should hold was not told',
        );
        const wanted = new WriteError('wanted', 'a', [], 'no');
        expect([wanted.message, wanted.said.id, wanted.cause]).toEqual([
            'what `a` should hold was not told',
            'forge.write.untold',
            'no',
        ]);
    });
});
