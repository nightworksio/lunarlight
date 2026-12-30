// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** XML is a way to write a document as text with tags, such as `<name>`. */
export function kindSyntax(): said.Message {
    return new said.Message('xml.kind.syntax', 'the markup is not written as XML writes it');
}

/** An element is a tag, what is in it, and the tag that ends it. One element may be in another. */
export function kindTooDeep(limit: number | bigint): said.Message {
    return new said.Message('xml.kind.too_deep', `elements are nested deeper than ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}
