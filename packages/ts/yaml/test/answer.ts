// What this package answers for a vector of `vectors/yaml/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them.

import { type Fields, fields, number, text } from '../../tools/vectors.ts';
import {
    Limits,
    type MergeKeys,
    type Node,
    Options,
    type Quoting,
    read,
    readAll,
    Sequence,
    Tagged,
    type Tree,
    Yaml,
    YamlError,
} from '../src/index.ts';
import { float } from './float.ts';

/** The largest integer every reader of JSON reads exactly. */
const SAFE = 2n ** 53n - 1n;

/** What this package answers for `input`, whose kind is the first directory of its case. */
export function answer(input: Fields): unknown {
    const {
        kind,
        how,
        text: written,
        limits,
        path,
        index,
        value: given,
        tags,
        merge_keys: mergeKeys,
        quoting,
    } = fields(input, [
        'kind',
        'how',
        'text',
        'limits',
        'path',
        'index',
        'value',
        'tags',
        'merge_keys',
        'quoting',
    ]);
    const bounds = (limits === undefined ? {} : fields(limits, ['bytes', 'depth', 'values'])) as {
        readonly bytes?: number;
        readonly depth?: number;
        readonly values?: number;
    };
    let within = new Limits();
    if (bounds.bytes !== undefined) {
        within = within.bytes(bounds.bytes);
    }
    if (bounds.depth !== undefined) {
        within = within.depth(bounds.depth);
    }
    const options: Options = new Options({
        limits: within,
        ...(bounds.values === undefined ? {} : { values: bounds.values }),
        tags: tags === true,
        ...(mergeKeys === undefined ? {} : { mergeKeys: text(mergeKeys) as MergeKeys }),
        ...(quoting === undefined ? {} : { quoting: text(quoting) as Quoting }),
    });
    const yaml = text(written);
    switch (kind) {
        case 'read':
            return value(read(yaml, options).root());
        case 'stream':
        case 'suite':
            return readAll(yaml, options).map((document) => value(document.root()));
        case 'where':
            try {
                return { read: value(read(yaml, options).root()) };
            } catch (error) {
                if (!(error instanceof YamlError)) {
                    throw error;
                }
                return { error: error.kind, at: error.at, line: error.line };
            }
        case 'node': {
            let node: Node | undefined = read(yaml, options).root();
            for (const step of Array.isArray(path) ? path.map((each) => text(each)) : []) {
                node =
                    node?.get(step) ?? (/^\d+$/.test(step) ? node?.item(Number(step)) : undefined);
            }
            if (node === undefined) {
                throw new TypeError('the path names no value');
            }
            return {
                at: node.at,
                text_at: node.textAt(yaml),
                style: node.style() ?? null,
                tag: node.tag() ?? null,
            };
        }
        case 'edit': {
            const steps = Array.isArray(path) ? path.map((step) => text(step)) : [];
            const file = Yaml.read(yaml, options);
            switch (how) {
                case 'put':
                    file.put(steps, treeOf(given));
                    break;
                case 'put_at':
                    file.putAt(steps, number(index), treeOf(given));
                    break;
                case 'set':
                    file.set(steps, treeOf(given));
                    break;
                case 'push':
                    file.push(steps, treeOf(given));
                    break;
                case 'insert_at':
                    file.insertAt(steps, number(index), treeOf(given));
                    break;
                case 'remove_at':
                    file.removeAt(steps, number(index));
                    break;
                default:
                    throw new TypeError(`edit/${String(how)} is no kind of edit this runner knows`);
            }
            return file.text;
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/**
 * The value an edit writes, as a vector writes one: an integer past a double's as `$integer`, a text
 * with its tag as `$tagged`, and a mapping as its members in `$mapping`.
 */
function treeOf(given: unknown): Tree {
    if (typeof given === 'number') {
        return BigInt(given);
    }
    if (given === null || typeof given === 'boolean' || typeof given === 'string') {
        return given;
    }
    if (Array.isArray(given)) {
        return given.map(treeOf);
    }
    const {
        $integer: integer,
        $tagged: tagged,
        $mapping: mapping,
    } = given as Record<string, unknown>;
    if (Array.isArray(mapping)) {
        return new Map(
            mapping.map((member: readonly unknown[]): readonly [string, Tree] => [
                text(member[0]),
                treeOf(member[1]),
            ]),
        );
    }
    if (Array.isArray(tagged)) {
        return new Tagged(text(tagged[0]), text(tagged[1]));
    }
    return BigInt(text(integer));
}

/**
 * The value of `root`, as a vector writes one. A walk of its own, with a list of what is still to
 * write, as a caller that does not trust the depth would walk it.
 */
function value(root: Node): unknown {
    type Step =
        | { readonly write: Node }
        | { readonly sequence: number }
        | { readonly mapping: readonly string[] };
    const steps: Step[] = [{ write: root }];
    const written: unknown[] = [];
    for (let step = steps.pop(); step !== undefined; step = steps.pop()) {
        if ('sequence' in step) {
            written.push(written.splice(written.length - step.sequence));
        } else if ('mapping' in step) {
            const values = written.splice(written.length - step.mapping.length);
            written.push(Object.fromEntries(step.mapping.map((key, at) => [key, values[at]])));
        } else {
            const held = step.write.value();
            const tag = step.write.tag();
            if (tag !== undefined) {
                written.push({ $tagged: [tag, held] });
            } else if (typeof held === 'bigint') {
                written.push(
                    held >= -SAFE && held <= SAFE ? Number(held) : { $integer: String(held) },
                );
            } else if (typeof held === 'number') {
                written.push(float(held));
            } else if (held === null || typeof held !== 'object') {
                written.push(held);
            } else if (held instanceof Sequence) {
                steps.push(
                    { sequence: held.length },
                    ...held
                        .items()
                        .reverse()
                        .map((write) => ({ write })),
                );
            } else {
                const members = held.members();
                const keys = members.map(([key]) => key.name());
                if (keys.some((key) => key.startsWith('$'))) {
                    throw new TypeError("a vector's document has a key that starts with `$`");
                }
                steps.push({ mapping: keys }, ...members.reverse().map(([, write]) => ({ write })));
            }
        }
    }
    return written.pop();
}
