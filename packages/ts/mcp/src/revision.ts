// The revisions of the protocol this server speaks, and which of them a client and a session settle
// on, as the Rust crate's `Revision` has them.

/**
 * A revision of the protocol, named by the date it was published on, which is how the protocol
 * writes it. A date written so sorts as it falls, so a rule that came with one revision is asked as
 * `revision >= JUNE_2025`.
 */
export type Revision = '2025-03-26' | '2025-06-18' | '2025-11-25' | '2026-07-28';

/** `2025-03-26`: the one revision that takes a batch of messages. */
export const MARCH_2025: Revision = '2025-03-26';

/** `2025-06-18`: titles, structured tool output and links to resources, and no batches. */
export const JUNE_2025: Revision = '2025-06-18';

/**
 * `2025-11-25`: arguments off a tool's schema are the tool's own failure, and a stream is primed
 * with an event to resume from.
 */
export const NOVEMBER_2025: Revision = '2025-11-25';

/**
 * `2026-07-28`: no session and no handshake. Each request says its revision and what its client can
 * do, and is answered by itself, as an `Exchange`.
 */
export const JULY_2026: Revision = '2026-07-28';

/** Every revision spoken, oldest first. */
export const REVISIONS: readonly Revision[] = [MARCH_2025, JUNE_2025, NOVEMBER_2025, JULY_2026];

/** The newest revision spoken. */
export const LATEST: Revision = JULY_2026;

/**
 * The newest revision that begins a session, which a client whose `initialize` asks for one this
 * server has no session of is answered with.
 */
export const GREETED: Revision = NOVEMBER_2025;

/**
 * The revision a request over HTTP is of where no header names one and nothing else tells, as the
 * protocol says to assume.
 */
export const ASSUMED: Revision = MARCH_2025;

/**
 * The revision `name` names, where it is one of those spoken. A name is compared as it is written,
 * so one with space around it or in another form is none.
 */
export function revisionNamed(name: string): Revision | undefined {
    return REVISIONS.find((revision) => revision === name);
}

/** The revision `name` names, where it is one a session speaks. */
export function revisionHeld(name: string): Revision | undefined {
    const named = revisionNamed(name);
    return named === undefined || stateless(named) ? undefined : named;
}

/**
 * The revision a session is held in once a client asked for `requested`: the same where a session
 * speaks it, as the protocol asks, and otherwise {@link GREETED}, which the client takes or
 * disconnects over.
 */
export function negotiate(requested: string): Revision {
    return revisionHeld(requested) ?? GREETED;
}

/** Whether each request is answered by itself, with no session, as from `2026-07-28` on. */
export function stateless(revision: Revision): boolean {
    return revision >= JULY_2026;
}

/** Whether a message may be a batch, an array of messages, which `2025-03-26` alone takes. */
export function batches(revision: Revision): boolean {
    return revision === MARCH_2025;
}
