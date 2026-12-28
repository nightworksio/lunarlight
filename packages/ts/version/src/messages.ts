// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A bump pattern says how the title of a proposal to change a package to another version is written. */
export function patternTooLong(limit: number | bigint): said.Message {
    return new said.Message('version.pattern.too_long', `a bump pattern is longer than ${limit} bytes`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** A bump pattern says how the title of a proposal to change a package to another version is written. A placeholder is a name between braces, in the place of which something else stands. */
export function patternUnclosed(): said.Message {
    return new said.Message('version.pattern.unclosed', 'a bump pattern closes each {placeholder}');
}

/** A bump pattern says how the title of a proposal to change a package to another version is written. The names between braces stay as they are. */
export function patternUnknown(placeholder: string): said.Message {
    return new said.Message('version.pattern.unknown', `a bump pattern names {package}, {from} and {to}, not {${placeholder}}`, [
        said.privately('placeholder', said.text(placeholder)),
    ]);
}

/** A bump pattern says how the title of a proposal to change a package to another version is written. The placeholder is one of `package`, `from` and `to`. */
export function patternRepeated(placeholder: string): said.Message {
    return new said.Message('version.pattern.repeated', `a bump pattern names {${placeholder}} once`, [
        said.publicly('placeholder', said.text(placeholder)),
    ]);
}

/** A bump pattern says how the title of a proposal to change a package to another version is written. The name between braces stays as it is. */
export function patternNoPackage(): said.Message {
    return new said.Message('version.pattern.no_package', 'a bump pattern names the package as {package}');
}
