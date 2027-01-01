// What this package answers for a vector of `vectors/jsonld/`, whose shapes are written at the head
// of `crates/lunarlight-jsonld/tests/vectors.rs`. The kind of a case is its first directory, or its
// first two under `duration/`, which `cases.ts` hands over as `kind`.

import { Limits as JsonLimits } from '@nightworksio/lunarlight-json';

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import {
    Limits,
    type Node,
    Options,
    type Page,
    read,
    readDuration,
    script,
    scriptText,
    writeDuration,
} from '../src/index.ts';

/** The limits a vector names, `{ bytes, depth }`, or `json`'s own where it names none. */
function jsonLimits(value: unknown): JsonLimits {
    if (value === undefined) {
        return new JsonLimits();
    }
    const { bytes, depth } = fields(value, ['bytes', 'depth']);
    return new JsonLimits(number(bytes), number(depth));
}

/** The options a vector names, each it leaves out the reader's own. */
function options(value: unknown): Options {
    let options = new Options();
    if (value === undefined) {
        return options;
    }
    const { page_bytes, html_depth, depth, json, vocabularies } = fields(value, [
        'page_bytes',
        'html_depth',
        'depth',
        'json',
        'vocabularies',
    ]);
    let limits = new Limits();
    if (page_bytes !== undefined) {
        limits = limits.pageBytes(number(page_bytes));
    }
    if (html_depth !== undefined) {
        limits = limits.htmlDepth(number(html_depth));
    }
    if (depth !== undefined) {
        limits = limits.depth(number(depth));
    }
    options = options.limits(limits.json(jsonLimits(json)));
    if (vocabularies !== undefined) {
        options = options.vocabularies(list(vocabularies).map(text));
    }
    return options;
}

/** Where a node is, as a vector writes it. */
const at = (node: Node): { block: number; path: readonly (string | number)[] } => ({
    block: node.block,
    path: node.json.path,
});

/** A page as a vector expects it. */
function page(read: Page): unknown {
    const data = read.data();
    return {
        blocks: read.blocks.map((block) => ({ span: block.span, text: block.text })),
        skipped: data
            .skipped()
            .map(([block, error]) => ({ block, error: error.kind, at: error.at })),
        stop:
            read.stop === undefined
                ? null
                : {
                      error: read.stop.kind,
                      at: read.stop.at,
                      line: read.stop.line,
                      ...(read.stop.limit === undefined ? {} : { limit: read.stop.limit }),
                  },
        nodes: data
            .nodes()
            .map((node) => ({ ...at(node), depth: node.depth, types: node.types() })),
    };
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'read': {
            const { html, options: given } = fields(rest, ['html', 'options']);
            return page(read(text(html), options(given)));
        }
        case 'is': {
            const { html, name, options: given } = fields(rest, ['html', 'name', 'options']);
            const wanted = text(name);
            return read(text(html), options(given))
                .data()
                .nodes()
                .filter((node) => node.is(wanted))
                .map(at);
        }
        case 'duration/read': {
            const { text: written } = fields(rest, ['text']);
            return String(readDuration(text(written)));
        }
        case 'duration/write': {
            const { nanoseconds } = fields(rest, ['nanoseconds']);
            return writeDuration(BigInt(text(nanoseconds)));
        }
        case 'script': {
            const { json, limits: given } = fields(rest, ['json', 'limits']);
            const bounds = jsonLimits(given);
            return {
                text: scriptText(text(json), bounds),
                element: script(text(json), bounds),
            };
        }
        default:
            throw new TypeError(`no kind of case ${text(kind)}`);
    }
}
