/**
 * The names a Model Context Protocol server is written in, as the Rust crate `lunarlight-mcp` holds
 * them.
 *
 * - A {@link Revision} is a revision of the protocol, and {@link negotiate} the one a client and
 *   this server settle on: `2025-11-25` and the two before it are spoken.
 * - {@link Limits} bound everything: a message's bytes and depth, the entries listed and the page
 *   they are listed by, the requests held unanswered, a batch, and the events a stream keeps.
 * - An {@link McpError} names its reason by the word every language uses, and holds nothing of a
 *   message.
 */

export { McpError, REASONS, type Reason, statusOf } from './error.ts';
export { type Bounds, Limits } from './limits.ts';
export * as method from './method.ts';
export {
    ASSUMED,
    JUNE_2025,
    LATEST,
    MARCH_2025,
    NOVEMBER_2025,
    REVISIONS,
    type Revision,
    batches,
    negotiate,
    revisionNamed,
} from './revision.ts';
