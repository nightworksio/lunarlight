// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** CBOR is the name of a way to write values as bytes. */
export function tooLong(): said.Message {
    return new said.Message('cbor.too_long', 'the CBOR is longer than is read');
}

/** CBOR is the name of a way to write values as bytes, and an item one value in it. */
export function truncated(): said.Message {
    return new said.Message('cbor.truncated', 'the CBOR ends inside an item');
}

/** A head is the bytes an item begins with, and RFC 8949 the standard that says how one is written. */
export function reserved(): said.Message {
    return new said.Message('cbor.reserved', "a head's additional information is one RFC 8949 reserves");
}

/** An item is one value of CBOR, such as a text or a list. */
export function indefinite(): said.Message {
    return new said.Message('cbor.indefinite', "an item's length is not given before it");
}

/** A head is the bytes an item begins with. */
export function notMinimal(): said.Message {
    return new said.Message('cbor.not_minimal', "a head's number is not written in its fewest bytes");
}

/** An item is one value of CBOR. A tag before it gives it another meaning, and none is read. */
export function tag(): said.Message {
    return new said.Message('cbor.tag', 'an item is tagged');
}

/** An item is one value of CBOR. */
export function float(): said.Message {
    return new said.Message('cbor.float', 'an item is a floating-point number');
}

/** An item is one value of CBOR. A simple value is a kind of one, and `false`, `true` and `null` the ones that are read. */
export function simple(): said.Message {
    return new said.Message('cbor.simple', 'an item is a simple value other than false, true and null');
}

/** UTF-8 is the name of an encoding of text and stays as it is. */
export function utf8(): said.Message {
    return new said.Message('cbor.utf8', 'a text is not UTF-8');
}

/** A map is a list of keys with a value each, and either may hold others. */
export function depth(): said.Message {
    return new said.Message('cbor.depth', 'a map or an array is nested deeper than is read');
}

/** An item is one value of CBOR. */
export function items(): said.Message {
    return new said.Message('cbor.items', 'the CBOR holds more items than are read');
}

/** A map is a list of keys with a value each, written in order of the keys. */
export function unsorted(): said.Message {
    return new said.Message('cbor.unsorted', "a map's key is written before the key it follows");
}

/** A map is a list of keys with a value each. */
export function duplicateKey(): said.Message {
    return new said.Message('cbor.duplicate_key', "a map's key is written twice");
}

/** An item is one value of CBOR, and the bytes hold one alone. */
export function trailing(): said.Message {
    return new said.Message('cbor.trailing', 'something follows the item');
}

/** What is one of the messages above. The number is the most that is read. */
export function partBytes(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('cbor.part.bytes', `${what.english}, which is ${most} byte`, given);
    }
    return new said.Message('cbor.part.bytes', `${what.english}, which is ${most} bytes`, given);
}

/** What is one of the messages above. The number is the most that is read. */
export function partLevels(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('cbor.part.levels', `${what.english}, which is ${most} level`, given);
    }
    return new said.Message('cbor.part.levels', `${what.english}, which is ${most} levels`, given);
}

/** What is one of the messages above. The number is the most that is read. */
export function partItems(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('cbor.part.items', `${what.english}, which is ${most} item`, given);
    }
    return new said.Message('cbor.part.items', `${what.english}, which is ${most} items`, given);
}
