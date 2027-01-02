/**
 * A message handed to a mail provider's HTTP API, and the provider's answer read, as the Rust
 * crate's `vendors` module writes and reads them; an entry of its own, so that the package's own
 * names no provider.
 *
 * Postmark and Resend take the message's parts as JSON and write the message themselves, Mailgun
 * takes it whole as a file of a form, Microsoft Graph takes it whole in base64, Gmail takes it whole
 * as an upload, and Amazon SES takes it whole inside a JSON request that the caller signs. Each caps its recipients and its size its
 * own way, names its refusals its own way, and answers with an id of its own or none.
 *
 * - {@link Api}, a provider's API at its base, with the credential its requests carry, each a
 *   `Secret`, and what the caller sets for every message.
 * - {@link Api.request} writes the request for one message, with the {@link Extras} a provider
 *   takes beside it, and refuses before anything is sent what the provider cannot carry.
 * - {@link Api.read} reads the answer as {@link Sent}, or throws a {@link VendorError} whose kind
 *   tells a rejected recipient, a rate limit with the wait asked for, a message too large, a
 *   credential refused, a provider that is down and any other refusal apart.
 * - {@link Api.messageIdRequest} asks Resend, which writes each message's `Message-ID` field
 *   itself, for the one it wrote into a message it sent, and {@link Api.readMessageId} reads it as
 *   a `MessageId`, so the next message replies to it.
 * - {@link inTurn} sends a message through a list of APIs in turn, the next asked where one refuses
 *   it for a reason another may not share, each step handing out the request to send.
 *
 * Nothing here sends a request: an Amazon SES request is signed by its caller, for the service
 * {@link SES_SERVICE}, and a Microsoft Graph or a Gmail token is the caller's.
 */

export {
    AWS_MOST_ERROR_BYTES,
    AWS_MOST_ERROR_DEPTH,
    AWS_MOST_ERROR_NAME,
    AWS_THROTTLED,
    MOST_ANSWER_BYTES,
    MOST_CODE,
    MOST_ID,
    type Sent,
    awsErrorName,
} from './vendors/answer.ts';
export {
    Api,
    type Extras,
    FORM_BOUNDARY,
    GMAIL_API,
    GRAPH_API,
    MAILGUN_API,
    MAILGUN_AU_API,
    MAILGUN_EU_API,
    MOST_GMAIL_BYTES,
    MOST_GRAPH_BYTES,
    MOST_MAILGUN_BYTES,
    MOST_MAILGUN_OPTIONS,
    MOST_MAILGUN_TAG,
    MOST_MAILGUN_TAGS,
    MOST_NAMED_TAG,
    MOST_POSTMARK_BYTES,
    MOST_POSTMARK_KEY,
    MOST_POSTMARK_METADATA,
    MOST_POSTMARK_RECIPIENTS,
    MOST_POSTMARK_TAG,
    MOST_POSTMARK_TAGS,
    MOST_POSTMARK_VALUE,
    MOST_RESEND_BYTES,
    MOST_RESEND_TO,
    MOST_SES_BYTES,
    MOST_SES_RECIPIENTS,
    POSTMARK_API,
    RESEND_API,
    SES_ENDPOINT,
    SES_SERVICE,
} from './vendors/api.ts';
export { type Next, Outcome, type TurnOptions, Waiting, inTurn } from './vendors/turn.ts';
export {
    PROVIDERS,
    type Provider,
    VENDOR_KINDS,
    type ServiceAnswer,
    VendorError,
    type VendorKind,
} from './vendors/error.ts';
