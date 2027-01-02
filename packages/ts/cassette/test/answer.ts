import { textOf } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
import { type Shape, segmentAfter, shapes } from '@nightworksio/lunarlight-redact';

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Body,
    Cassette,
    Ids,
    Limits,
    Matching,
    ReadError,
    Replay,
    Scrub,
    Strayed,
    Unanswered,
} from '../src/index.ts';

/** What a refusal names beside its kind: the name a misspelt one meant, where it has one. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    const meant = error instanceof ReadError ? error.meant : undefined;
    return meant === undefined ? {} : { meant };
}

/** A body as a vector writes it: its form and what it holds, or why it is left out. */
function body(held: Body): object {
    if ('omitted' in held) {
        return { omitted: held.omitted };
    }
    const written = textOf(held.bytes);
    return written === undefined
        ? { base64: base64(held.bytes), scrubbed: held.scrubbed }
        : { text: written, scrubbed: held.scrubbed };
}

/** What a reader makes of the cassette. */
function read(cassette: Cassette): object {
    return {
        recorded_at: cassette.recordedAt?.toISOString().replace('.000Z', 'Z') ?? null,
        exchanges: cassette.exchanges.map(({ request, answer, unconnected, latencyMs }) => ({
            request: {
                method: request.method,
                url: request.url,
                headers: request.headers,
                body: body(request.body),
            },
            ...(typeof answer === 'string'
                ? { failure: answer }
                : {
                      response: {
                          status: answer.status,
                          headers: answer.headers,
                          body: body(answer.body),
                      },
                  }),
            latency_ms: latencyMs ?? null,
            ...(unconnected === undefined ? {} : { unconnected }),
        })),
    };
}

/** The rules of a vector for which requests are the same. */
function matching(rules: unknown): Matching {
    const { paths, headers, query } = fields(rules ?? {}, ['paths', 'headers', 'query']);
    let matching = new Matching();
    for (const template of list(paths)) {
        matching = matching.path(text(template));
    }
    for (const name of list(headers)) {
        matching = matching.header(text(name));
    }
    return query === undefined ? matching : matching.query(list(query).map(text));
}

/** How many requests the cassette held no answer to. */
function unmatched(replay: Replay): readonly string[] {
    try {
        replay.finish();
        return [];
    } catch (error) {
        return (error as Strayed).unmatched;
    }
}

/** What a replay of `cassette` answers to each of `requests`. */
async function replayed(cassette: Cassette, input: Fields): Promise<object> {
    const replay = new Replay(cassette).matching(matching(input['matching']));
    if (input['repeating'] === true) {
        replay.repeating();
    }
    if (input['in_order'] === true) {
        replay.inOrder();
    }
    const answers: unknown[] = [];
    for (const one of list(input['requests'])) {
        const asked = fields(one, ['method', 'url', 'headers', 'body']);
        const before = unmatched(replay).length;
        try {
            const response = await replay.fetch(text(asked['url']), {
                method: text(asked['method']),
                headers: list(asked['headers']).map((header): [string, string] => {
                    const [name, value] = list(header).map(text);
                    return [name ?? '', value ?? ''];
                }),
                body: text(asked['body']),
            });
            answers.push({
                status: response.status,
                headers: [...response.headers],
                body: response.body === null ? null : await response.text(),
            });
        } catch (error) {
            answers.push(
                unmatched(replay).length > before ? null : { failure: (error as Unanswered).kind },
            );
        }
    }
    let unused: number[] = [];
    try {
        replay.finish();
    } catch (error) {
        unused = (error as Strayed).unused.map(([index]) => index);
    }
    return { answers, unmatched: unmatched(replay).length, unused };
}

/**
 * What a scrub of the rules `given` makes of `cassette`: its shapes beside those that ship, what it
 * knows, and what it replaces, renumbers and keeps.
 */
function scrubbed(cassette: Cassette, given: unknown): object {
    const { knowing, replacing, renumbering, keeping, showing, ...rest } = fields(given, [
        'knowing',
        'shapes',
        'replacing',
        'renumbering',
        'keeping',
        'showing',
        'at_most',
    ]);
    const { shapes: added, at_most: most } = rest;
    const own = list(added).map((shape): Shape => {
        const { name, pattern, after } = fields(shape, ['name', 'pattern', 'after']);
        return after === undefined
            ? { name: text(name), pattern: text(pattern) }
            : segmentAfter(text(name), text(after));
    });
    let scrub = new Scrub()
        .redacting({ shapes: [...shapes, ...own] })
        .knowing(list(knowing).map(text));
    for (const pair of list(replacing)) {
        const [from, to] = list(pair).map(text);
        scrub = scrub.replacing(from ?? '', to ?? '');
    }
    if (renumbering !== undefined) {
        const ids = renumbering as { fewest: number; most: number; first: number };
        scrub = scrub.renumbering(new Ids(ids.fewest, ids.most, ids.first));
    }
    for (const name of list(keeping)) {
        scrub = scrub.keeping(text(name));
    }
    for (const name of list(showing)) {
        scrub = scrub.showing(text(name));
    }
    if (most !== undefined) {
        scrub = scrub.atMost(most as number);
    }
    return read(scrub.scrubbed(cassette));
}

/** What this package answers for the `input` of a vector: what it reads, replays or scrubs. */
export async function answer(input: Fields): Promise<unknown> {
    const { file, cassette } = fields(input, [
        'file',
        'cassette',
        'requests',
        'repeating',
        'in_order',
        'matching',
        'limits',
        'scrub',
    ]);
    const written = file === undefined ? JSON.stringify(cassette) : text(file);
    const limits = input['limits'] as { bytes: number } | undefined;
    const found = Cassette.fromJson(written, new Limits(limits?.bytes));
    // A vector that sets the limits is not held to writing the file again.
    if (file !== undefined && limits === undefined && found.toJson() !== written) {
        throw new Error(`${found.toJson()}\nis written otherwise than\n${written}`);
    }
    if (input['scrub'] !== undefined) {
        return scrubbed(found, input['scrub']);
    }
    return input['requests'] === undefined ? read(found) : await replayed(found, input);
}
