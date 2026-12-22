import { describe, expect, test } from 'vitest';

import { Api, type Repository } from '@nightworksio/lunarlight-forge';

import { kindOf } from '../../forge/test/thrown.ts';
import { FileAt, MOST_TEXTS, texts } from '../src/index.ts';

/** `count` files at `state`, each at a path of its own. */
function files(count: number, reference = 'state'): FileAt[] {
    return Array.from({ length: count }, (_, at) => new FileAt(reference, `p/${String(at)}`));
}

/** What `flow` finds of the GraphQL answer `body`. */
function found(repository: Repository, asked: FileAt[], body: string): unknown {
    const flow = texts(repository, asked);
    flow.start();
    const step = flow.answer({ status: 200, headers: [], body });
    return step.act === 'done' ? step.found : step;
}

describe('many files read in one GraphQL query', () => {
    const github = Api.github().repository('acme/app');
    const gitlab = Api.gitlab().repository('acme/app');

    test('is one repeatable POST of as many files as a query reads', () => {
        const request = texts(github, files(MOST_TEXTS)).start();
        expect([request.method, request.url.expose(), request.repeatable]).toEqual([
            'POST',
            'https://api.github.com/graphql',
            true,
        ]);
        expect(request.body).toContain('"f99":"state:p/99"');
        expect(kindOf(() => texts(github, files(MOST_TEXTS + 1)))).toBe('too_many');
        expect(kindOf(() => texts(github, []))).toBe('empty');
        expect(texts(gitlab, files(MOST_TEXTS)).start().repeatable).toBe(true);
    });

    test('is asked of GitLab at one reference of a project named by its path alone', () => {
        const mixed = [new FileAt('state', 'a'), new FileAt('c0ffee', 'b')];
        expect(kindOf(() => texts(gitlab, mixed))).toBe('unsupported');
        expect(kindOf(() => texts(gitlab, [...files(1), new FileAt('other', 'b')]))).toBe(
            'unsupported',
        );
        expect(texts(gitlab, mixed.slice(0, 1)).start().url.expose()).toBe(
            'https://gitlab.com/api/graphql',
        );
        expect(kindOf(() => texts(Api.gitlab().project(90), files(1)))).toBe('unsupported');
        expect(kindOf(() => texts(Api.codeberg().repository('acme/app'), files(1)))).toBe(
            'unsupported',
        );
        expect(texts(github, mixed).start().url.expose()).toBe('https://api.github.com/graphql');
    });

    test('refuses a file of no reference or no path before anything is asked', () => {
        for (const [reference, path, kind] of [
            ['', 'a', 'bad_name'],
            ['r'.repeat(1025), 'a', 'bad_name'],
            ['s', '', 'bad_path'],
            ['s', 'a/../b', 'bad_path'],
        ] as const) {
            const asked = [new FileAt('s', 'a'), new FileAt(reference, path)];
            expect(
                kindOf(() => texts(github, asked)),
                `${reference} ${path}`,
            ).toBe(kind);
        }
        const file = new FileAt('state', 'a/b');
        expect([file.reference(), file.path()]).toEqual(['state', 'a/b']);
    });

    test("finds the bytes of each blob the answer holds whole, and none of any other's", () => {
        const two = [new FileAt('state', 'a'), new FileAt('state', 'b')];
        const blob = '{"text":"one","isBinary":false,"isTruncated":false,"byteSize":3}';
        const read = found(github, two, `{"data":{"repository":{"f0":${blob},"f1":null}}}`);
        expect(read).toEqual([new TextEncoder().encode('one'), undefined]);
        expect(found(github, two, '{"data":{"repository":null}}')).toEqual([undefined, undefined]);
        expect(found(gitlab, two, '{"data":{"project":null}}')).toEqual([undefined, undefined]);
        const nodes = '{"data":{"project":{"repository":{"blobs":{"nodes":{}}}}}}';
        expect(found(gitlab, two, nodes)).toEqual([undefined, undefined]);
        expect(kindOf(() => found(github, two, '{"data":null,"errors":[{"message":"no"}]}'))).toBe(
            'declined',
        );
    });

    test('is read with any client', async () => {
        const blob = '{"text":"one","isBinary":false,"isTruncated":false,"byteSize":3}';
        const body = `{"data":{"repository":{"f0":${blob}}}}`;
        const asked: string[] = [];
        const read = await texts(github, [new FileAt('state', 'a')]).run((request) => {
            asked.push(request.url.expose());
            return Promise.resolve({ status: 200, headers: [], body });
        });
        expect(read).toEqual([new TextEncoder().encode('one')]);
        expect(asked).toEqual(['https://api.github.com/graphql']);
    });

    test('finds the bytes of a blob neither binary nor cut short, and of no other', () => {
        const one = [new FileAt('state', 'a')];
        const hub = (isBinary: unknown, isTruncated: unknown): string => {
            const f0 = { text: 'one', isBinary, isTruncated, byteSize: 3 };
            return JSON.stringify({ data: { repository: { f0 } } });
        };
        expect(found(github, one, hub(false, false))).toEqual([new TextEncoder().encode('one')]);
        for (const [binary, cut] of [
            [true, false],
            [false, true],
            [true, true],
            [null, false],
            [false, null],
        ] as const) {
            expect(found(github, one, hub(binary, cut)), JSON.stringify([binary, cut])).toEqual([
                undefined,
            ]);
        }
    });

    test('finds no bytes of a blob with no text, or of no size that is a number', () => {
        const one = [new FileAt('state', 'a')];
        const hub = (text: unknown, byteSize: unknown): string => {
            const f0 = { text, isBinary: false, isTruncated: false, byteSize };
            return JSON.stringify({ data: { repository: { f0 } } });
        };
        expect(found(github, one, hub('', 0))).toEqual([new Uint8Array()]);
        for (const [text, size] of [
            [null, 4],
            [0, 1],
            [true, 4],
            ['', null],
            ['', false],
            ['', [0]],
        ] as const) {
            expect(found(github, one, hub(text, size)), JSON.stringify([text, size])).toEqual([
                undefined,
            ]);
        }
    });

    test("reads a blob's size as digits alone, whatever plane a character is of", () => {
        const one = [new FileAt('state', 'a')];
        const sized = (size: string): string => {
            const node = { path: 'a', rawTextBlob: 'one', size };
            return JSON.stringify({
                data: { project: { repository: { blobs: { nodes: [node] } } } },
            });
        };
        const bytes = new TextEncoder().encode('one');
        expect(found(gitlab, one, sized('3'))).toEqual([bytes]);
        expect(found(gitlab, one, sized('+3'))).toEqual([bytes]);
        // A mathematical digit and a face are each one character of two UTF-16 units: neither is
        // a digit, at the start of the size or after one.
        for (const size of ['\u{1D7D1}', '3\u{1F600}', '\u{1F600}3', '3a', '']) {
            expect(found(gitlab, one, sized(size)), size).toEqual([undefined]);
        }
    });
});
