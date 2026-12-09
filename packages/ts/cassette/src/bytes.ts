// The way a cassette reads bytes that is its own: the encoding of a form.

import { lossy } from '@nightworksio/lunarlight-bytes';
import { percentDecode } from '@nightworksio/lunarlight-http';

/** The pairs of the query or the form `text`, decoded, with what is no UTF-8 as U+FFFD. */
export function formPairs(text: string): [string, string][] {
    return text
        .split('&')
        .filter((pair) => pair !== '')
        .map((pair) => {
            const at = pair.indexOf('=');
            const [name, value] = at < 0 ? [pair, ''] : [pair.slice(0, at), pair.slice(at + 1)];
            return [formDecoded(name), formDecoded(value)];
        });
}

/** `text` with `+` as a space and each `%2F` as its byte. */
function formDecoded(text: string): string {
    return lossy(percentDecode(text.replaceAll('+', ' ')));
}
