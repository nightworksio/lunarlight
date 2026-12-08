<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

/**
 * What went wrong, by the name it has in every language.
 *
 * None of them holds what was refused. An address or a name may be anything whoever typed it put
 * there, and an SMTP server's words may repeat a user name or worse, so an error says what kind
 * of thing was wrong, and the server's codes, the stage of the dialogue, the place of a recipient
 * or a length where that helps. No `AUTH` line is ever part of one.
 */
enum Kind: string
{
    /** The text holds nothing. */
    case Empty = 'empty';

    /** The text holds a control character, a line break among them. */
    case Control = 'control';

    /** The text has no `@`, or text around its angle brackets. */
    case Unaddressed = 'unaddressed';

    /** The local part is not a dot-atom of at most {@see Address::MOST_LOCAL} bytes. */
    case BadLocal = 'bad_local';

    /** The domain is not ASCII labels of letters, digits and hyphens. */
    case BadDomain = 'bad_domain';

    /** The address is longer than {@see Address::MOST_ADDRESS} bytes. */
    case TooLong = 'too_long';

    /**
     * The display name holds a character that is not written in one, or is longer than
     * {@see Mailbox::MOST_NAME} bytes.
     */
    case BadName = 'bad_name';

    /** A message id is not a dot-atom, `@` and a domain. */
    case BadMessageId = 'bad_message_id';

    /** A message names no recipient. */
    case NoRecipient = 'no_recipient';

    /** A message names more than {@see Recipients::MOST} recipients. */
    case TooManyRecipients = 'too_many_recipients';

    /** A message names one address twice. */
    case RepeatedRecipient = 'repeated_recipient';

    /** A header field's name is not printable ASCII without a colon, or is longer than a field's name is written. */
    case BadFieldName = 'bad_field_name';

    /** A header field is one the writer writes itself, from the message's own parts, so that it stands once. */
    case ReservedField = 'reserved_field';

    /** An attachment's name is not one a file is saved by, or is longer than {@see Attachment::MOST_FILENAME} bytes. */
    case BadFilename = 'bad_filename';

    /** An attachment's media type is not a type and a subtype, is a composite one, or is too long. */
    case BadMediaType = 'bad_media_type';

    /** A message carries more than {@see Attachment::MOST} attachments. */
    case TooManyAttachments = 'too_many_attachments';

    /**
     * An inline part's content id is not a dot-atom, `@` and a domain, or is longer than
     * {@see MessageId::MOST} bytes.
     */
    case BadContentId = 'bad_content_id';

    /** A message carries two inline parts of one content id. */
    case RepeatedContentId = 'repeated_content_id';

    /** A message carries an inline part and no HTML to show it. */
    case InlineWithoutHtml = 'inline_without_html';

    /** A message is longer than its bound, or than the SMTP server takes. */
    case TooLarge = 'too_large';

    /**
     * A message holds a carriage return or a line feed that is not part of a CRLF pair, which a
     * server may read as a line's end and a client does not (RFC 5321 §2.3.8).
     */
    case BareLineEnd = 'bare_line_end';

    /** A message holds a line longer than RFC 5322 §2.1.1 allows. */
    case LineTooLong = 'line_too_long';

    /** The server answered with something that is no SMTP reply. */
    case UnreadableReply = 'unreadable_reply';

    /** The server answered with a reply longer than is read. */
    case ReplyTooLong = 'reply_too_long';

    /** The name the client greets the server with is neither a host name nor an address literal. */
    case BadHello = 'bad_hello';

    /** A user name or a password cannot be carried by its mechanism. */
    case BadCredentials = 'bad_credentials';

    /** The server refused what was asked, with a reply that is not transient. */
    case Refused = 'refused';

    /** The server answered with a transient failure (a `4xx` reply): the same may pass later. */
    case Transient = 'transient';

    /** The server does not offer STARTTLS, which the dialogue requires. */
    case NoStartTls = 'no_starttls';

    /** The server sent more after its answer to STARTTLS, before TLS began. */
    case Injected = 'injected';

    /** The server sent a reply nothing asked for. */
    case OutOfTurn = 'out_of_turn';

    /** The server does not offer the mechanism the dialogue signs in by. */
    case NoMechanism = 'no_mechanism';

    /** The dialogue would send a credential over a connection that is not secured. */
    case Cleartext = 'cleartext';

    /** The server does not offer SMTPUTF8, which an address beyond ASCII needs. */
    case NoSmtpUtf8 = 'no_smtputf8';

    /**
     * The dialogue was handed what it did not ask for: bytes while it waits for TLS, or after it
     * ended, or a TLS it did not ask for.
     */
    case Unasked = 'unasked';

    /** What it says, in the words the Rust crate says it in. */
    public function sentence(): string
    {
        return match ($this) {
            self::Empty => 'it is empty',
            self::Control => 'it holds a control character, such as a line break',
            self::Unaddressed => 'it is no address: write it as local@domain or as Name <local@domain>',
            self::BadLocal => "its local part is not letters, digits and !#$%&'*+-/=?^_`{|}~ in runs joined by single "
                . 'dots, at most ' . Address::MOST_LOCAL . ' bytes',
            self::BadDomain => 'its domain is not labels of ASCII letters, digits and hyphens joined by single dots, '
                . 'each at most ' . Address::MOST_LABEL . ' bytes and starting and ending with a letter or digit; '
                . 'write an international domain in its xn-- form',
            self::TooLong => 'it is longer than the ' . Address::MOST_ADDRESS . ' bytes an address holds',
            self::BadName => 'its display name is longer than ' . Mailbox::MOST_NAME . ' bytes, or holds a control '
                . 'character, a line separator, a quote, a backslash, < or >',
            self::BadMessageId => 'the message id is not a dot-atom, @ and a domain',
            self::NoRecipient => 'the message names no recipient',
            self::TooManyRecipients => 'the message names more than the ' . Recipients::MOST
                . ' recipients every mail server takes in one message',
            self::RepeatedRecipient => 'the message names one address twice',
            self::BadFieldName => "the header field's name is not printable ASCII without a colon, "
                . 'of a length a line holds',
            self::ReservedField => 'the header field is one the message writes itself from its own parts',
            self::BadFilename => "the attachment's name is empty, . or .., longer than " . Attachment::MOST_FILENAME
                . ' bytes, or holds a control character, a line separator, a quote, a slash, a backslash or a '
                . 'character that hides or reorders text',
            self::BadMediaType => "the attachment's media type is not a type and a subtype of letters, digits and "
                . '!#$&-^_.+ of at most ' . Attachment::MOST_MEDIA_TYPE . ' bytes, or is a multipart or message type',
            self::TooManyAttachments => 'the message carries more than the ' . Attachment::MOST
                . ' attachments it may',
            self::BadContentId => "the inline part's content id is not a dot-atom, @ and a domain of at most "
                . MessageId::MOST . ' bytes',
            self::RepeatedContentId => 'the message carries two inline parts of one content id',
            self::InlineWithoutHtml => 'the message carries an inline part and no HTML to show it',
            self::TooLarge => 'the message is larger than it may be',
            self::BareLineEnd => 'the message holds a carriage return or a line feed outside a CRLF pair',
            self::LineTooLong => 'the message holds a line longer than the 998 bytes a line holds',
            self::UnreadableReply => 'the SMTP server answered with something that is no SMTP reply',
            self::ReplyTooLong => 'the SMTP server answered with a reply longer than is read',
            self::BadHello => 'the name the client greets with is neither a host name nor an address literal',
            self::BadCredentials => 'the user name or the password holds a character its mechanism cannot carry',
            self::Refused => 'the SMTP server refused',
            self::Transient => 'the SMTP server asked to be tried again later',
            self::NoStartTls => 'the SMTP server does not offer STARTTLS, which the dialogue requires; someone '
                . 'between may have removed it, or the server takes TLS on another port',
            self::Injected => 'the SMTP server sent more after its answer to STARTTLS, before TLS began, which '
                . 'someone between may have added',
            self::OutOfTurn => 'the SMTP server sent a reply nothing asked for',
            self::NoMechanism => 'the SMTP server does not offer the mechanism the dialogue signs in by',
            self::Cleartext => 'the connection is not secured, and a credential is not sent over it',
            self::NoSmtpUtf8 => 'the SMTP server does not offer SMTPUTF8, '
                . 'which an address beyond ASCII needs (RFC 6531)',
            self::Unasked => 'the dialogue was handed what it did not ask for',
        };
    }
}
