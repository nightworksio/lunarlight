// Whether a client reaches a host name that holds an A-label, as the Rust crate asks UTS #46:
// answered alike on every platform, whatever its `URL` makes of a host of ASCII alone.
import { fromPunycode } from '@nightworksio/lunarlight-bytes';

/** What an A-label starts with. */
const ACE = 'xn--';

/**
 * Whether a client reaches `name`, a host name by the grammar, in lower case and without the dot of
 * its root: whether UTS #46 gives it back as it is written.
 *
 * It is asked of the platform's `URL` as the text its A-labels write: every release maps, checks
 * and encodes a host that is not ASCII, where some take a host of ASCII alone as it is written, so
 * `xn--a` would be reached on those and not on the others. A label that writes none, one written
 * otherwise than its text is encoded, and a text the platform refuses or writes otherwise all
 * come back as another name, or as none. A name with no A-label comes back as it is.
 */
export function reached(name: string): boolean {
    const url = `https://${name.split('.').map(written).join('.')}`;
    return URL.canParse(url) && new URL(url).hostname === name;
}

/**
 * The text an A-label writes, or the label itself where it is none. A label that writes no text
 * stands empty, which makes another name.
 */
function written(label: string): string {
    return label.startsWith(ACE)
        ? String.fromCodePoint(...(fromPunycode(label.slice(ACE.length)) ?? []))
        : label;
}
