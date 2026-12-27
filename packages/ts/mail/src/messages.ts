// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** It is said of an e-mail address, written as `local@domain` or with a name before it. */
export function kindEmpty(): said.Message {
    return new said.Message('mail.kind.empty', 'it is empty');
}

/** It is said of an e-mail address, written as `local@domain` or with a name before it. */
export function kindControl(): said.Message {
    return new said.Message('mail.kind.control', 'it holds a control character, such as a line break');
}

/** It is said of an e-mail address, written as `local@domain` or with a name before it. */
export function kindUnaddressed(): said.Message {
    return new said.Message('mail.kind.unaddressed', 'it is no address: write it as local@domain or as Name <local@domain>');
}

/** It is said of an e-mail address, written as `local@domain` or with a name before it. The local part is what stands before the `@`. */
export function kindBadLocal(most: number | bigint): said.Message {
    return new said.Message('mail.kind.bad_local', `its local part is not letters, digits and !#$%&'*+-/=?^_\`{|}~ in runs joined by single dots, at most ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of an e-mail address, written as `local@domain` or with a name before it. The domain is what stands after the `@`, and a label a part of it between two dots. */
export function kindBadDomain(most: number | bigint): said.Message {
    return new said.Message('mail.kind.bad_domain', `its domain is not labels of ASCII letters, digits and hyphens joined by single dots, each at most ${most} bytes and starting and ending with a letter or digit, the last no number; write an international domain in its xn-- form and an address in brackets`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of an e-mail address, written as `local@domain` or with a name before it. */
export function kindTooLong(most: number | bigint): said.Message {
    return new said.Message('mail.kind.too_long', `it is longer than the ${most} bytes an address holds`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of an e-mail address, written as `local@domain` or with a name before it. */
export function kindBadName(most: number | bigint): said.Message {
    return new said.Message('mail.kind.bad_name', `its display name is longer than ${most} bytes, or holds a control character, a line separator, a quote, a backslash, < or >`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of a mail that is to be sent. A message id is a text by which a mail is known. */
export function kindBadMessageId(): said.Message {
    return new said.Message('mail.kind.bad_message_id', 'the message id is not a dot-atom, @ and a domain');
}

/** It is said of a mail that is to be sent. */
export function kindNoRecipient(): said.Message {
    return new said.Message('mail.kind.no_recipient', 'the message names no recipient');
}

/** It is said of a mail that is to be sent. */
export function kindTooManyRecipients(most: number | bigint): said.Message {
    return new said.Message('mail.kind.too_many_recipients', `the message names more than the ${most} recipients every mail server takes in one message`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of a mail that is to be sent. */
export function kindRepeatedRecipient(): said.Message {
    return new said.Message('mail.kind.repeated_recipient', 'the message names one address twice');
}

/** It is said of a mail that is to be sent. A header field is a line at the head of a mail. */
export function kindBadFieldName(): said.Message {
    return new said.Message('mail.kind.bad_field_name', "the header field's name is not printable ASCII without a colon, of a length a line holds");
}

/** It is said of a mail that is to be sent. A header field is a line at the head of a mail. */
export function kindReservedField(): said.Message {
    return new said.Message('mail.kind.reserved_field', 'the header field is one the message writes itself from its own parts');
}

/** It is said of a file that goes with a mail. */
export function kindBadFilename(most: number | bigint): said.Message {
    return new said.Message('mail.kind.bad_filename', `the attachment's name is empty, . or .., longer than ${most} bytes, or holds a control character, a line separator, a quote, a slash, a backslash or a character that hides or reorders text`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of a file that goes with a mail. A media type says what a file is, such as `image/png`. */
export function kindBadMediaType(most: number | bigint): said.Message {
    return new said.Message('mail.kind.bad_media_type', `the attachment's media type is not a type and a subtype of letters, digits and !#$&-^_.+ of at most ${most} bytes, or is a multipart or message type`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of a file that goes with a mail. */
export function kindTooManyAttachments(most: number | bigint): said.Message {
    return new said.Message('mail.kind.too_many_attachments', `the message carries more than the ${most} attachments it may`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** An inline part is a picture or another file that the text of a mail shows by its content id. */
export function kindBadContentId(most: number | bigint): said.Message {
    return new said.Message('mail.kind.bad_content_id', `the inline part's content id is not a dot-atom, @ and a domain of at most ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** An inline part is a picture or another file that the text of a mail shows by its content id. */
export function kindRepeatedContentId(): said.Message {
    return new said.Message('mail.kind.repeated_content_id', 'the message carries two inline parts of one content id');
}

/** An inline part is a picture or another file that the text of a mail shows by its content id. */
export function kindInlineWithoutHtml(): said.Message {
    return new said.Message('mail.kind.inline_without_html', 'the message carries an inline part and no HTML to show it');
}

/** It is said of a mail that is to be sent. */
export function kindTooLarge(): said.Message {
    return new said.Message('mail.kind.too_large', 'the message is larger than it may be');
}

/** It is said of a mail that is to be sent. CRLF is the pair of characters that ends a line. */
export function kindBareLineEnd(): said.Message {
    return new said.Message('mail.kind.bare_line_end', 'the message holds a carriage return or a line feed outside a CRLF pair');
}

/** It is said of a mail that is to be sent. */
export function kindLineTooLong(): said.Message {
    return new said.Message('mail.kind.line_too_long', 'the message holds a line longer than the 998 bytes a line holds');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindUnreadableReply(): said.Message {
    return new said.Message('mail.kind.unreadable_reply', 'the SMTP server answered with something that is no SMTP reply');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindReplyTooLong(): said.Message {
    return new said.Message('mail.kind.reply_too_long', 'the SMTP server answered with a reply longer than is read');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The client is what sends the mail. */
export function kindBadHello(): said.Message {
    return new said.Message('mail.kind.bad_hello', 'the name the client greets with is neither a host name nor an address literal');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The mechanism is the way the client signs in. */
export function kindBadCredentials(): said.Message {
    return new said.Message('mail.kind.bad_credentials', 'the user name or the password holds a character its mechanism cannot carry');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindRefused(): said.Message {
    return new said.Message('mail.kind.refused', 'the SMTP server refused');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindTransient(): said.Message {
    return new said.Message('mail.kind.transient', 'the SMTP server asked to be tried again later');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. STARTTLS and TLS secure the connection. */
export function kindNoStarttls(): said.Message {
    return new said.Message('mail.kind.no_starttls', 'the SMTP server does not offer STARTTLS, which the dialogue requires; someone between may have removed it, or the server takes TLS on another port');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. STARTTLS and TLS secure the connection. */
export function kindInjected(): said.Message {
    return new said.Message('mail.kind.injected', 'the SMTP server sent more after its answer to STARTTLS, before TLS began, which someone between may have added');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindOutOfTurn(): said.Message {
    return new said.Message('mail.kind.out_of_turn', 'the SMTP server sent a reply nothing asked for');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The mechanism is the way the client signs in. */
export function kindNoMechanism(): said.Message {
    return new said.Message('mail.kind.no_mechanism', 'the SMTP server does not offer the mechanism the dialogue signs in by');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. A credential is what the client signs in with. */
export function kindCleartext(): said.Message {
    return new said.Message('mail.kind.cleartext', 'the connection is not secured, and a credential is not sent over it');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. SMTPUTF8 is what a server calls it to take such an address. */
export function kindNoSmtputf8(): said.Message {
    return new said.Message('mail.kind.no_smtputf8', 'the SMTP server does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindUnasked(): said.Message {
    return new said.Message('mail.kind.unasked', 'the dialogue was handed what it did not ask for');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. */
export function kindUnanswered(): said.Message {
    return new said.Message('mail.kind.unanswered', 'the connection to the SMTP server could not be made or broke off, or the server said nothing in time');
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringGreeting(fault: said.Message): said.Message {
    return new said.Message('mail.during.greeting', `${fault.english} in its greeting`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringHello(fault: said.Message): said.Message {
    return new said.Message('mail.during.hello', `${fault.english} in its answer to EHLO`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringStarttls(fault: said.Message): said.Message {
    return new said.Message('mail.during.starttls', `${fault.english} in its answer to STARTTLS`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringAuth(fault: said.Message): said.Message {
    return new said.Message('mail.during.auth', `${fault.english} in its answer to AUTH`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringMail(fault: said.Message): said.Message {
    return new said.Message('mail.during.mail', `${fault.english} in its answer to MAIL FROM`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringRecipient(fault: said.Message): said.Message {
    return new said.Message('mail.during.recipient', `${fault.english} in its answer to RCPT TO`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringData(fault: said.Message): said.Message {
    return new said.Message('mail.during.data', `${fault.english} in its answer to DATA`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own. */
export function duringContent(fault: said.Message): said.Message {
    return new said.Message('mail.during.content', `${fault.english} in its answer to the message`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The recipient is a place in the list of those the mail is for, counted from 0. The fault is a message of its own. */
export function moreRecipient(fault: said.Message, at: number | bigint): said.Message {
    return new said.Message('mail.more.recipient', `${fault.english}, for the envelope's recipient ${at} counted from 0, so the message went to no one`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/** The code is a number a server answered with. The fault is a message of its own. */
export function moreCode(fault: said.Message, code: number | bigint): said.Message {
    return new said.Message('mail.more.code', `${fault.english} (${code})`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('code', said.whole(code)),
    ]);
}

/** The codes are what a server answered with. The fault is a message of its own. */
export function moreCodes(fault: said.Message, code: number | bigint, enhanced: string): said.Message {
    return new said.Message('mail.more.codes', `${fault.english} (${code} ${enhanced})`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('code', said.whole(code)),
        said.publicly('enhanced', said.text(enhanced)),
    ]);
}

/** It is said of a mail that is to be sent. The fault is a message of its own. */
export function moreSizes(fault: said.Message, bytes: number | bigint, most: number | bigint): said.Message {
    return new said.Message('mail.more.sizes', `${fault.english}: it is ${bytes} bytes, and may be ${most}`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('bytes', said.whole(bytes)),
        said.publicly('most', said.whole(most)),
    ]);
}

/** It is said of a mail that is to be sent. The fault is a message of its own. */
export function moreWritten(fault: said.Message): said.Message {
    return new said.Message('mail.more.written', `${fault.english}, after the whole message was written, so it may have been delivered`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The fault is a message of its own. The connection is one too, and says how it failed. */
export function moreConnection(fault: said.Message, connection: said.Message): said.Message {
    return new said.Message('mail.more.connection', `${fault.english}: ${connection.english}`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('connection', said.nested(connection.said)),
    ]);
}

/** The provider is a service that sends mail. The fault is a message of its own. */
export function vendorsOf(provider: string, fault: said.Message): said.Message {
    return new said.Message('mail.vendors.of', `${provider}: ${fault.english}`, [
        said.publicly('provider', said.text(provider)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The provider is a service that sends mail. The fault is a message of its own. The code is the provider's own word for the refusal. */
export function vendorsAnswered(fault: said.Message, status: number | bigint, code: string): said.Message {
    return new said.Message('mail.vendors.answered', `${fault.english} (${status} ${code})`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('status', said.whole(status)),
        said.privately('code', said.text(code)),
    ]);
}

/** The provider is a service that sends mail. The fault is a message of its own. How is a word such as `timed_out`. */
export function vendorsUnanswered(fault: said.Message, how: string): said.Message {
    return new said.Message('mail.vendors.unanswered', `${fault.english} (${how})`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('how', said.text(how)),
    ]);
}

/** The provider is a service that sends mail. The fault is a message of its own. The wait is a number of seconds. */
export function vendorsWait(fault: said.Message, wait: string): said.Message {
    return new said.Message('mail.vendors.wait', `${fault.english}, and asked to wait ${wait} s`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('wait', said.text(wait)),
    ]);
}

/** The provider is a service that sends mail. The fault is a message of its own. */
export function vendorsRecipients(fault: said.Message, count: number | bigint, most: number | bigint): said.Message {
    return new said.Message('mail.vendors.recipients', `${fault.english}: it is ${count} recipients, and may be ${most}`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('count', said.whole(count)),
        said.publicly('most', said.whole(most)),
    ]);
}

/** The provider is a service that sends mail. */
export function vendorsKindBadUrl(): said.Message {
    return new said.Message('mail.vendors.kind.bad_url', 'the base URL is not https, or plain http to this machine');
}

/** The provider is a service that sends mail. */
export function vendorsKindBadDomain(): said.Message {
    return new said.Message('mail.vendors.kind.bad_domain', 'the sending domain is not labels of ASCII letters, digits and hyphens joined by single dots');
}

/** The provider is a service that sends mail. */
export function vendorsKindBadUser(): said.Message {
    return new said.Message('mail.vendors.kind.bad_user', 'the sending user is empty, . or ..');
}

/** The provider is a service that sends mail. */
export function vendorsKindAsciiOnly(): said.Message {
    return new said.Message('mail.vendors.kind.ascii_only', 'the provider takes addresses of ASCII alone');
}

/** The provider is a service that sends mail. A blind copy goes to somebody the others do not see. `Bcc` is the field that names them. */
export function vendorsKindBlindUnwritten(): said.Message {
    return new said.Message('mail.vendors.kind.blind_unwritten', "the provider reads the recipients from the message's fields alone, and the message has blind copies and no Bcc field: write it with its Bcc field, or send each blind copy a message of its own");
}

/** The provider is a service that sends mail. */
export function vendorsKindTooManyRecipients(): said.Message {
    return new said.Message('mail.vendors.kind.too_many_recipients', 'the message names more recipients than the provider takes');
}

/** The provider is a service that sends mail. */
export function vendorsKindTooLarge(): said.Message {
    return new said.Message('mail.vendors.kind.too_large', 'the message is larger than the provider takes');
}

/** The provider is a service that sends mail. A tag and a metadata entry are texts that go with a mail for whoever sends it. */
export function vendorsKindBadTag(): said.Message {
    return new said.Message('mail.vendors.kind.bad_tag', 'a tag or a metadata entry holds characters the provider does not take, is longer than it takes or names a key twice, or there are more of them than it takes');
}

/** The provider is a service that sends mail. A thread is a row of mails that answer each other. */
export function vendorsKindBadThread(): said.Message {
    return new said.Message('mail.vendors.kind.bad_thread', 'the thread is not an id the provider gives');
}

/** The provider is a service that sends mail. */
export function vendorsKindBadId(): said.Message {
    return new said.Message('mail.vendors.kind.bad_id', "the message's id is not one the provider gives");
}

/** The provider is a service that sends mail. The boundary is a line that parts a form. */
export function vendorsKindHoldsBoundary(): said.Message {
    return new said.Message('mail.vendors.kind.holds_boundary', 'the message holds the boundary of the form it is sent in');
}

/** The provider is a service that sends mail. */
export function vendorsKindUnsupported(): said.Message {
    return new said.Message('mail.vendors.kind.unsupported', 'the provider takes nothing of what is asked');
}

/** The provider is a service that sends mail. */
export function vendorsKindRejectedRecipient(): said.Message {
    return new said.Message('mail.vendors.kind.rejected_recipient', 'the provider refused a recipient');
}

/** The provider is a service that sends mail. */
export function vendorsKindRateLimited(): said.Message {
    return new said.Message('mail.vendors.kind.rate_limited', 'the provider refused for its rate limit or its quota');
}

/** The provider is a service that sends mail. A credential is what the application proves itself by. */
export function vendorsKindAuthFailed(): said.Message {
    return new said.Message('mail.vendors.kind.auth_failed', 'the provider did not take the credential, or it may not send');
}

/** The provider is a service that sends mail. */
export function vendorsKindProviderDown(): said.Message {
    return new said.Message('mail.vendors.kind.provider_down', 'the provider failed on its side');
}

/** The provider is a service that sends mail. */
export function vendorsKindTransient(): said.Message {
    return new said.Message('mail.vendors.kind.transient', 'the provider asked to be asked again later');
}

/** The provider is a service that sends mail. */
export function vendorsKindRefused(): said.Message {
    return new said.Message('mail.vendors.kind.refused', 'the provider refused the request');
}

/** The provider is a service that sends mail. The reference is the provider's own description. */
export function vendorsKindBadAnswer(): said.Message {
    return new said.Message('mail.vendors.kind.bad_answer', 'the provider answered with what its reference does not write');
}

/** The provider is a service that sends mail. */
export function vendorsKindUnanswered(): said.Message {
    return new said.Message('mail.vendors.kind.unanswered', 'the request got no answer');
}
