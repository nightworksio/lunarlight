// Why an address, a message or an SMTP dialogue was refused, the same kinds in every language.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** The most bytes of a local part (RFC 5321 §4.5.3.1.1). */
export const MOST_LOCAL = 64;
/** The most bytes of a domain's label (RFC 1035 §2.3.4). */
export const MOST_LABEL = 63;
/**
 * The most bytes of a domain, written with its dots: RFC 5321 §4.5.3.1.2 allows 255, but a name DNS
 * can look up is at most 255 bytes on the wire, one of which goes to each label's length and one to
 * the root, so the longest a domain can be and still be reached is two bytes less.
 */
export const MOST_DOMAIN = 253;
/** The most bytes of an address: a path of at most 256 bytes less its angle brackets (RFC 5321 §4.5.3.1.3). */
export const MOST_ADDRESS = 254;
/** The most bytes of a display name. */
export const MOST_NAME = 256;
/** The most recipients a message is sent to: the fewest an SMTP server must take (RFC 5321 §4.5.3.1.8). */
export const MOST_RECIPIENTS = 100;
/** The most bytes of an attachment's name: what a file's name holds on the file systems a reader saves it to. */
export const MOST_FILENAME = 255;
/** The most bytes of a media type: a type and a subtype of at most 127 characters each and the slash between them (RFC 6838 §4.2). */
export const MOST_MEDIA_TYPE = 255;
/** The most attachments one message carries, its inline parts among them. */
export const MOST_ATTACHMENTS = 100;
/** The most bytes of a message id between its angle brackets: what a line holds with its field's name. */
export const MOST_MESSAGE_ID = 960;

/**
 * What each kind of error says, by the name it has in every language. None of them holds what was
 * refused: an address or a name may be anything whoever typed it put there, and an SMTP server's
 * words may repeat a user name or worse.
 */
/** What went wrong, by the name it has in every language. */
export type Kind =
    | 'empty'
    | 'control'
    | 'unaddressed'
    | 'bad_local'
    | 'bad_domain'
    | 'too_long'
    | 'bad_name'
    | 'bad_message_id'
    | 'no_recipient'
    | 'too_many_recipients'
    | 'repeated_recipient'
    | 'bad_field_name'
    | 'reserved_field'
    | 'bad_filename'
    | 'bad_media_type'
    | 'too_many_attachments'
    | 'bad_content_id'
    | 'repeated_content_id'
    | 'inline_without_html'
    | 'too_large'
    | 'bare_line_end'
    | 'line_too_long'
    | 'unreadable_reply'
    | 'reply_too_long'
    | 'bad_hello'
    | 'bad_credentials'
    | 'refused'
    | 'transient'
    | 'no_starttls'
    | 'injected'
    | 'out_of_turn'
    | 'no_mechanism'
    | 'cleartext'
    | 'no_smtputf8'
    | 'unasked';

/** What each kind says. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    empty: messages.kindEmpty,
    control: messages.kindControl,
    unaddressed: messages.kindUnaddressed,
    bad_local: () => messages.kindBadLocal(MOST_LOCAL),
    bad_domain: () => messages.kindBadDomain(MOST_LABEL),
    too_long: () => messages.kindTooLong(MOST_ADDRESS),
    bad_name: () => messages.kindBadName(MOST_NAME),
    bad_message_id: messages.kindBadMessageId,
    no_recipient: messages.kindNoRecipient,
    too_many_recipients: () => messages.kindTooManyRecipients(MOST_RECIPIENTS),
    repeated_recipient: messages.kindRepeatedRecipient,
    bad_field_name: messages.kindBadFieldName,
    reserved_field: messages.kindReservedField,
    bad_filename: () => messages.kindBadFilename(MOST_FILENAME),
    bad_media_type: () => messages.kindBadMediaType(MOST_MEDIA_TYPE),
    too_many_attachments: () => messages.kindTooManyAttachments(MOST_ATTACHMENTS),
    bad_content_id: () => messages.kindBadContentId(MOST_MESSAGE_ID),
    repeated_content_id: messages.kindRepeatedContentId,
    inline_without_html: messages.kindInlineWithoutHtml,
    too_large: messages.kindTooLarge,
    bare_line_end: messages.kindBareLineEnd,
    line_too_long: messages.kindLineTooLong,
    unreadable_reply: messages.kindUnreadableReply,
    reply_too_long: messages.kindReplyTooLong,
    bad_hello: messages.kindBadHello,
    bad_credentials: messages.kindBadCredentials,
    refused: messages.kindRefused,
    transient: messages.kindTransient,
    no_starttls: messages.kindNoStarttls,
    injected: messages.kindInjected,
    out_of_turn: messages.kindOutOfTurn,
    no_mechanism: messages.kindNoMechanism,
    cleartext: messages.kindCleartext,
    no_smtputf8: messages.kindNoSmtputf8,
    unasked: messages.kindUnasked,
};

/** Every kind of error. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` says, without where in a dialogue or what a server answered. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/** Where in a dialogue a server answered, as an error names it. */
export type Stage =
    'greeting' | 'hello' | 'starttls' | 'auth' | 'mail' | 'recipient' | 'data' | 'message';

/** What was refused, said to be in what the server answered at each stage. */
const DURING: Readonly<Record<Stage, (fault: Message) => Message>> = {
    greeting: messages.duringGreeting,
    hello: messages.duringHello,
    starttls: messages.duringStarttls,
    auth: messages.duringAuth,
    mail: messages.duringMail,
    recipient: messages.duringRecipient,
    data: messages.duringData,
    message: messages.duringContent,
};

/** What of a dialogue is part of an error's reason. */
export interface Context {
    /** Where in the dialogue it went wrong. */
    readonly stage?: Stage;
    /** The server's three-digit code, where its reply is the reason. */
    readonly code?: number;
    /** The server's enhanced status code (RFC 3463), such as `5.7.8`, where its reply gave one. */
    readonly enhanced?: string | undefined;
    /** The place of the recipient the server refused, in the envelope's order from 0, never its address. */
    readonly recipient?: number;
    /** How many bytes the message is, and how many it may be, where its size is the reason. */
    readonly sizes?: readonly [number, number];
}

/**
 * Why an address, a message or an SMTP dialogue was refused, with the stage, the server's codes,
 * the recipient's place and the lengths that did not fit where they are part of the reason; never
 * the server's words, which may repeat what the client said.
 */
export class MailError extends Error implements Says {
    override readonly name = 'MailError';
    /** What it says, in no language. */
    readonly said: Said;
    /** What went wrong, by the name it has in every language. */
    readonly kind: Kind;
    /** What of the dialogue is part of the reason. */
    readonly context: Context;

    constructor(kind: Kind, context: Context = {}) {
        const message = saying(kind, context);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.context = context;
    }

    /** Whether the same may pass if it is tried again later: the server answered with a transient failure. */
    get transient(): boolean {
        return this.kind === 'transient';
    }

    /** The same error, with `more` of the dialogue. */
    with(more: Context): MailError {
        return new MailError(this.kind, { ...this.context, ...more });
    }
}

/** The reason, then the stage, the recipient's place, the server's codes and the sizes, where there are any. */
function saying(kind: Kind, { stage, code, enhanced, recipient, sizes }: Context): Message {
    let said = SAID[kind]();
    if (stage !== undefined) {
        said = DURING[stage](said);
    }
    if (recipient !== undefined) {
        said = messages.moreRecipient(said, recipient);
    }
    if (code !== undefined) {
        said =
            enhanced === undefined
                ? messages.moreCode(said, code)
                : messages.moreCodes(said, code, enhanced);
    }
    return sizes === undefined ? said : messages.moreSizes(said, ...sizes);
}
