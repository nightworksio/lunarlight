/**
 * Recording HTTP exchanges to a file with the secrets scrubbed, and replaying them.
 *
 * A test against a real service is slow and needs a credential. A recording of one is neither,
 * provided the credential never reaches the file.
 *
 * - {@link Recorder}, a `fetch` around another that keeps what it sends, and {@link Scrub}, which
 *   says what is kept of it and what is replaced, with {@link Ids} for the ids that change with
 *   every recording.
 * - {@link Cassette}, which is read from a file's text and written to it.
 * - {@link Replay}, a `fetch` that answers from a cassette, and {@link Matching}, which says which
 *   requests are the same.
 * - No files. The text comes from the caller and goes back to it.
 *
 * The format is `schemas/cassette.schema.json`, of which {@link VERSION} is 1: a file of another
 * version is refused. The Rust crate `lunarlight-cassette` answers the vectors in
 * `vectors/cassette/` as this package does.
 *
 * Scrubbing looks for what it knows, and what it does not know stays. So a recording is not handed
 * over while the leak gate finds in it a secret the recorder was told of, one the scrub knows, or a
 * credential in a header or beside the name of one. The gate shares no code with what removes
 * credentials, and reads a text as JSON, URLs, XML, Base64, hexadecimal, quoted-printable and UTF-16
 * write one. A secret that nobody named, in a place nothing tells of, is found by neither: read a new
 * recording before it is committed.
 */

export { type Body, Held, type Left, type Omission, OMISSIONS } from './body.ts';
export {
    Answered,
    Asked,
    type Exchange,
    type Failure,
    type Header,
    type Recording,
} from './cassette.ts';
export { Cassette } from './file.ts';
export { Ids } from './ids.ts';
export { REDACTED, Secret } from '@nightworksio/lunarlight-secret';
export { type Part, type Place, type Side } from './leak.ts';
export { Matching, type SameBody } from './matching.ts';
export { BYTES, Limits, ReadError, type ReadErrorKind, VERSION, type Wanted } from './read.ts';
export type { Clock } from '@nightworksio/lunarlight-clock';
export { Recorder } from './recorder.ts';
export { Replay, Strayed } from './replay.ts';
export { Refused, type RefusedKind, SHORTEST_FROM_URL, Scrub } from './scrub.ts';
export { type Fetch, Sent } from './sent.ts';
export { TemplateError, type TemplateErrorKind } from './template.ts';
export { Unanswered } from './unanswered.ts';
