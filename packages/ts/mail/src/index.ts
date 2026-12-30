/**
 * Mail as values: a message written as RFC 5322 writes one, with its addresses, encoded words,
 * folding, alternatives and attachments, and an SMTP dialogue (RFC 5321) that hands out the bytes
 * to send and reads the bytes received, so it runs over any stream on any runtime and against a
 * recording. It answers the shared vectors of `vectors/mail/` as the Rust crate does.
 */

export { Address, MOST_MESSAGE_ID, Mailbox, MessageId } from './address.ts';
export { isHostName } from './characters.ts';
export { Attachment, MIXED_BOUNDARY, MOST_BASE64_LINE, RELATED_BOUNDARY } from './attachment.ts';
export { Auth, type Mechanism } from './auth.ts';
export { Dialogue, NEXTS, type Opening, QUIT, type Step, port } from './dialogue.ts';
export {
    type Context,
    KINDS,
    type Kind,
    MOST_ADDRESS,
    MOST_ATTACHMENTS,
    MOST_DOMAIN,
    MOST_FILENAME,
    MOST_LABEL,
    MOST_LOCAL,
    MOST_MEDIA_TYPE,
    MOST_NAME,
    MOST_RECIPIENTS,
    MailError,
    type Stage,
    says,
} from './error.ts';
export { MOST_ENCODED_LINE, MOST_ENCODED_WORD, MOST_FIELD_NAME, MOST_HEADER_LINE } from './head.ts';
export {
    MOST_LINE,
    MOST_QUOTED_LINE,
    addressField,
    date,
    oneLine,
    quotedPrintable,
    stuffed,
    unstructuredField,
} from './mail.ts';
export {
    BOUNDARY,
    Envelope,
    type List,
    Message,
    type Position,
    Recipients,
    type Written,
} from './message.ts';
export { MOST_REPLY, MOST_REPLY_LINE, MOST_REPLY_LINES, type Reply, Replies } from './reply.ts';
