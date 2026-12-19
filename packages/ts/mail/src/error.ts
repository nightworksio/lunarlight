// Why an address, a message or an SMTP dialogue was refused, the same kinds in every language.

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

const SENTENCES: Readonly<Record<Kind, string>> = {
    empty: 'it is empty',
    control: 'it holds a control character, such as a line break',
    unaddressed: 'it is no address: write it as local@domain or as Name <local@domain>',
    bad_local: `its local part is not letters, digits and !#$%&'*+-/=?^_\`{|}~ in runs joined by single dots, at most ${MOST_LOCAL} bytes`,
    bad_domain: `its domain is not labels of ASCII letters, digits and hyphens joined by single dots, each at most ${MOST_LABEL} bytes and starting and ending with a letter or digit, the last no number; write an international domain in its xn-- form and an address in brackets`,
    too_long: `it is longer than the ${MOST_ADDRESS} bytes an address holds`,
    bad_name: `its display name is longer than ${MOST_NAME} bytes, or holds a control character, a line separator, a quote, a backslash, < or >`,
    bad_message_id: 'the message id is not a dot-atom, @ and a domain',
    no_recipient: 'the message names no recipient',
    too_many_recipients: `the message names more than the ${MOST_RECIPIENTS} recipients every mail server takes in one message`,
    repeated_recipient: 'the message names one address twice',
    bad_field_name:
        "the header field's name is not printable ASCII without a colon, of a length a line holds",
    reserved_field: 'the header field is one the message writes itself from its own parts',
    bad_filename: `the attachment's name is empty, . or .., longer than ${MOST_FILENAME} bytes, or holds a control character, a line separator, a quote, a slash, a backslash or a character that hides or reorders text`,
    bad_media_type: `the attachment's media type is not a type and a subtype of letters, digits and !#$&-^_.+ of at most ${MOST_MEDIA_TYPE} bytes, or is a multipart or message type`,
    too_many_attachments: `the message carries more than the ${MOST_ATTACHMENTS} attachments it may`,
    bad_content_id: `the inline part's content id is not a dot-atom, @ and a domain of at most ${MOST_MESSAGE_ID} bytes`,
    repeated_content_id: 'the message carries two inline parts of one content id',
    inline_without_html: 'the message carries an inline part and no HTML to show it',
    too_large: 'the message is larger than it may be',
    bare_line_end: 'the message holds a carriage return or a line feed outside a CRLF pair',
    line_too_long: 'the message holds a line longer than the 998 bytes a line holds',
    unreadable_reply: 'the SMTP server answered with something that is no SMTP reply',
    reply_too_long: 'the SMTP server answered with a reply longer than is read',
    bad_hello: 'the name the client greets with is neither a host name nor an address literal',
    bad_credentials: 'the user name or the password holds a character its mechanism cannot carry',
    refused: 'the SMTP server refused',
    transient: 'the SMTP server asked to be tried again later',
    no_starttls:
        'the SMTP server does not offer STARTTLS, which the dialogue requires; someone between may have removed it, or the server takes TLS on another port',
    injected:
        'the SMTP server sent more after its answer to STARTTLS, before TLS began, which someone between may have added',
    out_of_turn: 'the SMTP server sent a reply nothing asked for',
    no_mechanism: 'the SMTP server does not offer the mechanism the dialogue signs in by',
    cleartext: 'the connection is not secured, and a credential is not sent over it',
    no_smtputf8:
        'the SMTP server does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)',
    unasked: 'the dialogue was handed what it did not ask for',
};

/** Every kind of error. */
export const KINDS: readonly Kind[] = Object.keys(SENTENCES) as Kind[];

/** Where in a dialogue a server answered, as an error names it. */
export type Stage =
    'greeting' | 'hello' | 'starttls' | 'auth' | 'mail' | 'recipient' | 'data' | 'message';

/** What each stage says it was, as a sentence names it. */
const STAGES: Readonly<Record<Stage, string>> = {
    greeting: 'in its greeting',
    hello: 'in its answer to EHLO',
    starttls: 'in its answer to STARTTLS',
    auth: 'in its answer to AUTH',
    mail: 'in its answer to MAIL FROM',
    recipient: 'in its answer to RCPT TO',
    data: 'in its answer to DATA',
    message: 'in its answer to the message',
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
export class MailError extends Error {
    override readonly name = 'MailError';
    /** What went wrong, by the name it has in every language. */
    readonly kind: Kind;
    /** What of the dialogue is part of the reason. */
    readonly context: Context;

    constructor(kind: Kind, context: Context = {}) {
        super(sentence(kind, context));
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
function sentence(kind: Kind, { stage, code, enhanced, recipient, sizes }: Context): string {
    let said: string = SENTENCES[kind];
    if (stage !== undefined) {
        said += ` ${STAGES[stage]}`;
    }
    if (recipient !== undefined) {
        said += `, for the envelope's recipient ${recipient} counted from 0, so the message went to no one`;
    }
    if (code !== undefined) {
        said += enhanced === undefined ? ` (${code})` : ` (${code} ${enhanced})`;
    }
    if (sizes !== undefined) {
        said += `: it is ${sizes[0]} bytes, and may be ${sizes[1]}`;
    }
    return said;
}
