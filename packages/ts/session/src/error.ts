// Why a session's id is not drawn, its key not read, or a request refused, by the same kinds as in
// Rust.

import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

/**
 * What went wrong, by the name it has in every language. The first two refuse a request, which its
 * sender is told of; the rest are the caller's own input and the host's source of random bytes.
 */
export type Kind = 'cross_origin' | 'form_token' | 'bad_key' | 'bad_origin' | 'unrandom';

/** What each kind means, as a sentence without its full stop, word for word what the crate says. */
const SAYS: Readonly<Record<Kind, string>> = {
    cross_origin: "the request was sent by another site's page",
    form_token: "the request does not carry its session's form token",
    bad_key: 'a kept key is not `sha256:` and 64 lowercase hex digits',
    bad_origin: 'an origin is no URL of https or http with a host',
    unrandom: 'no random bytes could be drawn',
};

/** Every kind, in the order Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/** What it means that a request is refused: nothing it asks for is done. */
const REFUSED = 'Nothing the request asked for was done.';

/** What it means that the caller's own input was refused. */
const UNMADE = 'No session was begun, found or checked.';

/** What happened, what it means and what to do, for each kind. */
function explained(kind: Kind): readonly [string, string, string] {
    switch (kind) {
        case 'cross_origin':
            return [
                "Another site's page sent the request.",
                REFUSED,
                "Send it again from the application's own page.",
            ];
        case 'form_token':
            return [
                "The request does not carry its form's token.",
                REFUSED,
                'Reload the page and send the form again.',
            ];
        case 'bad_key':
            return [
                "A session's kept key is not written as one.",
                UNMADE,
                "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256.",
            ];
        case 'bad_origin':
            return [
                'An origin the application names as its own is not one.',
                UNMADE,
                'Name each origin as a browser does, such as `https://notes.example`.',
            ];
        default:
            return [
                'No random bytes could be drawn.',
                UNMADE,
                'Check that the host has a source of random bytes; no id is made from a weaker one.',
            ];
    }
}

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAYS[kind];
}

/**
 * Whether `kind` refuses a request, which its sender is told of, rather than the caller's own input
 * or a means of the host that failed, which is the application's to fix.
 */
export function refused(kind: Kind): boolean {
    return kind === 'cross_origin' || kind === 'form_token';
}

/** Why a session's id is not drawn, its key not read, or a request refused. */
export class SessionError extends Error implements Explain {
    override readonly name = 'SessionError';
    /** What went wrong, the same in every language. */
    readonly kind: Kind;

    /** @internal */
    constructor(kind: Kind, cause?: string) {
        super(cause === undefined ? SAYS[kind] : `${SAYS[kind]}: ${cause}`);
        this.kind = kind;
    }

    explain(code: Code): Problem {
        const [what, means, todo] = explained(this.kind);
        return new Problem(code, what, means, todo, this.message);
    }
}
