// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [messages.kindSyntax(), 'the text is not YAML', 'yaml.kind.syntax', {}],
    [messages.kindEmpty(), 'the text holds no document', 'yaml.kind.empty', {}],
    [messages.kindDocuments(), 'the text holds more than one document', 'yaml.kind.documents', {}],
    [messages.kindTag(), 'a value is written with a tag', 'yaml.kind.tag', {}],
    [messages.kindMergeKey(), 'a mapping has a merge key', 'yaml.kind.merge_key', {}],
    [messages.kindKey(), 'a key is not a scalar', 'yaml.kind.key', {}],
    [messages.kindDuplicateKey(), 'a mapping has a key twice', 'yaml.kind.duplicate_key', {}],
    [messages.kindAlias(), 'an alias names the value it is inside', 'yaml.kind.alias', {}],
    [messages.kindOverflow(), 'an integer is larger than 64 bits hold', 'yaml.kind.overflow', {}],
    [
        messages.kindTooLarge(1),
        'the text is longer than 1 byte',
        'yaml.kind.too_large',
        { limit: 1 },
    ],
    [
        messages.kindTooLarge(2),
        'the text is longer than 2 bytes',
        'yaml.kind.too_large',
        { limit: 2 },
    ],
    [
        messages.kindTooDeep(2),
        'the text nests deeper than 2 once its aliases are expanded',
        'yaml.kind.too_deep',
        { limit: 2 },
    ],
    [
        messages.kindTooMany(1),
        'the text holds more than 1 value once its aliases are expanded',
        'yaml.kind.too_many',
        { limit: 1 },
    ],
    [
        messages.kindTooMany(2),
        'the text holds more than 2 values once its aliases are expanded',
        'yaml.kind.too_many',
        { limit: 2 },
    ],
    [
        messages.kindTooLong(1),
        'the values say more than 1 byte once the aliases are expanded',
        'yaml.kind.too_long',
        { limit: 1 },
    ],
    [
        messages.kindTooLong(2),
        'the values say more than 2 bytes once the aliases are expanded',
        'yaml.kind.too_long',
        { limit: 2 },
    ],
    [messages.kindNoPath(), 'the path names no value', 'yaml.kind.no_path', {}],
    [
        messages.kindMismatch(),
        'the path steps into a value of another kind',
        'yaml.kind.mismatch',
        {},
    ],
    [
        messages.kindNotScalar(),
        'the path names a sequence or a mapping',
        'yaml.kind.not_scalar',
        {},
    ],
    [
        messages.kindShared(),
        'the path reaches its value through an alias or an anchor',
        'yaml.kind.shared',
        {},
    ],
    [messages.kindFlow(), 'a key would be added to a flow mapping', 'yaml.kind.flow', {}],
    [
        messages.kindLayout(),
        'the item cannot be added or taken out with the rest as it is',
        'yaml.kind.layout',
        {},
    ],
    [
        messages.kindLongKey(),
        'a key to add is too long to be read back as one',
        'yaml.kind.long_key',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
