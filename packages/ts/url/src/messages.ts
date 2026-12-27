// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The URL is read by the platform the program runs on, such as a browser, which says no more. A URL is the address of a page or a service.
 *
 * `url.platform.invalid`
 */
export function platformInvalid(): said.Message {
    return new said.Message('url.platform.invalid', 'the text is no URL');
}
