// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request. */
export function credentialRefused(): said.Message {
    return new said.Message('http.credential.refused', 'the credential is empty, or holds a character its header cannot carry as it is written');
}
