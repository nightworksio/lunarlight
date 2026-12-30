// JSON a stranger wrote, read as one value only where no object in it names a key twice. Of two
// members with one key, `JSON.parse` keeps the later and other readers the first, so a token whose
// `aud` is written twice says one thing here and another to whoever reads it next. The json
// package reads the text first and refuses such a one, as the Rust crate's `lunarlight-json` does,
// and the value is then read as serde_json reads it.

import { jsonTree, textOf } from '@nightworksio/lunarlight-shared';
import { JsonError, Limits, parseUnique } from '@nightworksio/lunarlight-json';

/**
 * What `bytes` holds, in a list of one, as `jsonTree` reads it, where no object in it names a key
 * twice: `repeated` where one does, and nothing where it is no JSON. How many bytes are read is
 * the caller's to bound before; how deep is the json package's 128.
 */
export function uniqueTree(bytes: Uint8Array): [unknown] | 'repeated' | undefined {
    const text = textOf(bytes);
    if (text === undefined) {
        return undefined;
    }
    try {
        parseUnique(text, new Limits(bytes.length));
    } catch (error) {
        return error instanceof JsonError && error.kind === 'repeated' ? 'repeated' : undefined;
    }
    return jsonTree(bytes);
}

/** What `bytes` holds, read as {@link uniqueTree} reads it, or nothing where it is not read. */
export function uniqueValue(bytes: Uint8Array): unknown {
    const read = uniqueTree(bytes);
    return read === 'repeated' ? undefined : read?.[0];
}
