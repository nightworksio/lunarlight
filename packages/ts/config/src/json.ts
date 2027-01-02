// A value at a path of a JSON file, read and set as the json package reads and edits one: a step is a
// key of an object, or the index of an item where the path has reached an array.

import { columnOf, stepIndex, thrownAs, utf8 } from '@nightworksio/lunarlight-shared';
import {
    DEPTH,
    type Document,
    JsonError,
    Limits as JsonLimits,
    NewValue,
    type Node,
    parse,
    type Step,
} from '@nightworksio/lunarlight-json';

import { ConfigError } from './error.ts';
import type { Limits } from './limits.ts';
import { within } from './lines.ts';

/** A whole number as JSON writes one, with no fraction and no exponent. */
const WHOLE = /^-?(?:0|[1-9]\d*)$/u;

/**
 * The value at `path` of the JSON `text` as text: a string as it reads, a whole number as it is
 * written, a boolean as `true` or `false`, and nothing for any other.
 */
export function gotJson(text: string, path: readonly string[], limits: Limits): string | undefined {
    const [, node] = followed(read(text, limits).root(), path);
    const said = node?.said;
    return node?.kind === 'number' && !WHOLE.test(String(said)) ? undefined : said?.toString();
}

/**
 * The JSON `text` with the value at `path` set to `value`, the keys on the way added: a number where
 * a whole number is there and `value` is one, a boolean where a boolean is and `value` is one, and a
 * string otherwise.
 */
export function setJson(
    text: string,
    path: readonly string[],
    value: string,
    limits: Limits,
): string {
    const document = read(text, limits);
    const [steps, old] = followed(document.root(), path);
    if (old?.kind === 'array' || old?.kind === 'object') {
        // What it holds would go without a word, so it is not written over.
        throw ConfigError.json('not_scalar', text, old.span[0], path);
    }
    const written = refusing(text, limits, () =>
        document.put(steps, fresh(old, value)).apply(text),
    );
    within(written, limits, 'all');
    return written;
}

/** `value` as it is written over `old`. */
function fresh(old: Node | undefined, value: string): NewValue {
    if (old?.kind === 'number' && WHOLE.test(String(old.said)) && WHOLE.test(value)) {
        return NewValue.number(value);
    }
    return old?.kind === 'bool' && (value === 'true' || value === 'false')
        ? NewValue.bool(value === 'true')
        : NewValue.string(value);
}

/**
 * The JSON `text`, read. Its bytes and its lines, on the lines JSON has, which its errors are placed
 * on, are counted before it is read and once it is written, and the reader is held to the same bytes, so that an edit writes no further than they
 * reach: what a wide indentation nests grows with the square of how deep it goes.
 */
function read(text: string, limits: Limits): Document {
    within(text, limits, 'all');
    return refusing(text, limits, () => parse(text, new JsonLimits(limits.mostBytes())));
}

/**
 * What `run` answers of `text`, a refusal of the json package as this package's error: an edit past
 * the bytes of `limits`, or the json package's depth, as a file past them is refused, where the edit
 * is, on the lines JSON has.
 */
function refusing<T>(text: string, limits: Limits, run: () => T): T {
    try {
        return run();
    } catch (error) {
        // The json package refuses a text, and an edit of one, with nothing but a `JsonError`.
        const refused = thrownAs(error, JsonError);
        if (refused.kind === 'too_large' || refused.kind === 'too_deep') {
            const { at, line } = refused;
            const column = columnOf(utf8(text), at, true);
            const limit = refused.kind === 'too_large' ? limits.mostBytes() : DEPTH;
            throw ConfigError.bound(refused.kind, limit, { at, line, column });
        }
        throw ConfigError.read('json', refused, text);
    }
}

/**
 * The steps of `path` from `root`, each an index where it has reached an array and a key otherwise,
 * and the value they lead to, where they do.
 */
function followed(root: Node, path: readonly string[]): readonly [Step[], Node | undefined] {
    let node: Node | undefined = root;
    const steps = path.map((key) => {
        const step = (node?.kind === 'array' ? stepIndex(key) : undefined) ?? key;
        node = node === undefined ? undefined : child(node, step);
        return step;
    });
    return [steps, node];
}

/** The value one `step` within `holder`: the last member of an object with that key, or an item. */
function child({ kind, children }: Node, step: Step): Node | undefined {
    if (typeof step === 'number') {
        return children[step];
    }
    return kind === 'object' ? children.findLast((member) => member.name() === step) : undefined;
}
