// The revisions of the protocol a session speaks, and which of them a client and this server settle
// on, as the Rust crate's `Revision` has them.

/**
 * A revision of the protocol, named by the date it was published on, which is how the protocol
 * writes it. A date written so sorts as it falls, so a rule that came with one revision is asked as
 * `revision >= JUNE_2025`.
 */
export type Revision = '2025-03-26' | '2025-06-18' | '2025-11-25';

/** `2025-03-26`: the one revision that takes a batch of messages. */
export const MARCH_2025: Revision = '2025-03-26';

/** `2025-06-18`: titles, structured tool output and links to resources, and no batches. */
export const JUNE_2025: Revision = '2025-06-18';

/**
 * `2025-11-25`: arguments off a tool's schema are the tool's own failure, and a stream is primed
 * with an event to resume from.
 */
export const NOVEMBER_2025: Revision = '2025-11-25';

/** Every revision spoken, oldest first. */
export const REVISIONS: readonly Revision[] = [MARCH_2025, JUNE_2025, NOVEMBER_2025];

/**
 * The newest revision spoken, which a client that asks for one this server does not speak is
 * answered with.
 */
export const LATEST: Revision = NOVEMBER_2025;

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

/**
 * The revision a session is held in once a client asked for `requested`: the same where it is
 * spoken, as the protocol asks, and otherwise the newest, which the client takes or disconnects
 * over.
 */
export function negotiate(requested: string): Revision {
    return revisionNamed(requested) ?? LATEST;
}

/** Whether a message may be a batch, an array of messages, which `2025-03-26` alone takes. */
export function batches(revision: Revision): boolean {
    return revision === MARCH_2025;
}
