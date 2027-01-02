// The content coding an answer is sent in, chosen by a request's `Accept-Encoding` (RFC 9110,
// section 12.5.3), and what the answer says beside it, as the Rust crate's `coding` module chooses.

import { lower, trimmed } from '@nightworksio/lunarlight-shared';

/** The coding of gzip (section 8.4.1.3). */
export const GZIP_CODING = 'gzip';
/** No coding at all, as `Accept-Encoding` names it. */
export const IDENTITY_CODING = 'identity';
/** The header a client says its codings in, which {@link varying} is given. */
export const ACCEPT_ENCODING = 'Accept-Encoding';
/** How many entries of an `Accept-Encoding` are read, as a stranger sends the field. */
export const MOST_CODINGS = 32;

/** What stands for every coding not named beside it, and in `Vary` for anything of a request. */
const ANY = '*';

/** What an entry of the field names: a token. */
const TOKEN = /^[!#$%&'*+\-.^`|~\w]+$/;

/** What follows the `;` of an entry that has a weight. */
const WEIGHT = /^[\t ]*[Qq]=(0(?:\.\d{0,3})?|1(?:\.0{0,3})?)$/;

/** The older names of two codings (section 8.4.1). */
const OLDER: ReadonlyMap<string, string> = new Map([
    ['x-gzip', GZIP_CODING],
    ['x-compress', 'compress'],
]);

/** The one name of the coding `name` is: a name carries no case, and two have an older one. */
function plain(name: string): string {
    const small = lower(name);
    return OLDER.get(small) ?? small;
}

/** The least weight `field` gives each coding it names; an entry not written as one is passed over. */
function weights(field: string): ReadonlyMap<string, number> {
    const found = new Map<string, number>();
    for (const text of field.split(',', MOST_CODINGS)) {
        const entry = trimmed(text, ' \t');
        const at = entry.indexOf(';');
        const coding = at === -1 ? entry : trimmed(entry.slice(0, at), ' \t');
        const written = at === -1 ? '1' : WEIGHT.exec(entry.slice(at + 1))?.[1];
        if (written !== undefined && TOKEN.test(coding)) {
            const name = plain(coding);
            const weight = Number(written);
            found.set(name, Math.min(weight, found.get(name) ?? weight));
        }
    }
    return found;
}

/**
 * The coding of `offered` that suits the client best whose request has the `Accept-Encoding`
 * `field`, several lines of it joined by commas, or nothing where it takes none of them.
 *
 * `offered` is every coding the answer can be sent in, the one the server likes best first, and
 * {@link IDENTITY_CODING} among them where it can be sent as it is. Of those the client weighs the
 * same the first is chosen. A coding is taken where the field names it, or `*` stands for it, with
 * a weight that is not 0; `identity` is taken as well where nothing names it, after every other. A
 * request with no field is answered with `identity` where that is offered, as a client that names no
 * coding may read none. An entry that is not written as one is passed over, as is every one after
 * the first {@link MOST_CODINGS}.
 */
export function chosenCoding(
    field: string | undefined,
    offered: readonly string[],
): string | undefined {
    if (field === undefined) {
        return offered.find((coding) => plain(coding) === IDENTITY_CODING) ?? offered[0];
    }
    const weighed = weights(field);
    // Under every weight there is, so that what is refused or not named is never chosen.
    let best = -1;
    let chosen: string | undefined;
    for (const coding of offered) {
        const name = plain(coding);
        const said = weighed.get(name) ?? weighed.get(ANY);
        const unnamed = name === IDENTITY_CODING ? 0 : -1;
        const rank = said === 0 ? -1 : (said ?? unnamed);
        if (rank > best) {
            best = rank;
            chosen = coding;
        }
    }
    return chosen;
}

/**
 * The `Vary` of an answer that was chosen by the request's header `name`, beside what it says
 * already, `present`, several lines of it joined by commas. The header is named once, whatever its
 * case, and a `*` stays that alone. It belongs on every answer the header might have changed, one it
 * left as it is among them, as a cache learns from whichever it holds.
 */
export function varying(present: string | undefined, name: string): string {
    const members = (present ?? '').split(',').map((member) => trimmed(member, ' \t'));
    const named = members.filter((member) => member !== '');
    if (name === ANY || named.includes(ANY)) {
        return ANY;
    }
    const there = named.some((member) => lower(member) === lower(name));
    return (there ? named : [...named, name]).join(', ');
}

/**
 * The `ETag` of an answer whose bytes are not the ones `tag` was made of, packed on the way out for
 * one: the same tag, weak. Nothing where `tag` is not an entity tag in printable ASCII, and the
 * answer then has none. A strong tag says two answers are the same to the byte (section 8.8.3); a
 * weak one is still told `304`, and no part of one answer is joined to the other.
 */
export function weakenedTag(tag: string): string | undefined {
    const quoted = /^(?:W\/)?("[!#-~]*")$/.exec(tag)?.[1];
    return quoted === undefined ? undefined : `W/${quoted}`;
}
