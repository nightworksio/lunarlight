// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The name is that of a host, such as example.org; a label is a part of it between two dots.
 *
 * `idna.host.empty`
 */
export function hostEmpty(): said.Message {
    return new said.Message('idna.host.empty', 'the host name is empty');
}

/**
 * The name is that of a host, such as example.org; a label is a part of it between two dots.
 *
 * `idna.host.too_long`
 */
export function hostTooLong(): said.Message {
    return new said.Message('idna.host.too_long', 'the host name is longer than a name is');
}

/**
 * The name is that of a host, such as example.org; a label is a part of it between two dots.
 *
 * `idna.host.empty_label`
 */
export function hostEmptyLabel(): said.Message {
    return new said.Message('idna.host.empty_label', 'the host name has an empty label');
}

/**
 * The name is that of a host, such as example.org; a label is a part of it between two dots.
 *
 * `idna.host.label_too_long`
 */
export function hostLabelTooLong(): said.Message {
    return new said.Message('idna.host.label_too_long', 'the host name has a label longer than a label is');
}

/**
 * The name is that of a host, such as example.org; a label is a part of it between two dots.
 *
 * `idna.host.character`
 */
export function hostCharacter(): said.Message {
    return new said.Message('idna.host.character', 'the host name holds a character other than a letter, digit, hyphen or dot');
}

/**
 * The name is that of a host, such as example.org; a label is a part of it between two dots.
 *
 * `idna.host.hyphen`
 */
export function hostHyphen(): said.Message {
    return new said.Message('idna.host.hyphen', 'the host name has a label that begins or ends with a hyphen');
}
