// Why an XML file is not read, or a value not written into one.

import type { Message } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** How deep the elements of a file may be nested. */
export const XML_MOST_DEPTH = 128;

/**
 * Why an XML file is refused, by the word every language uses, `xml_` and what is wrong as a PHP
 * file's reasons are `php_` and theirs: `xml_doctype` for a document type, which is never read;
 * `xml_entity` for a reference to one that is not of the five XML defines; `xml_no_root` for a file
 * with no element; `xml` for one that is not XML; and `xml_unwritable` for a value with a character
 * no spelling makes XML. Elements nested past {@link XML_MOST_DEPTH} are `too_deep`, a bound as in
 * every format.
 */
export type XmlReason = 'xml_doctype' | 'xml_entity' | 'xml_no_root' | 'xml' | 'xml_unwritable';

/** What each reason says, as the Rust crate's `xml::Reason` says it. */
export const XML_SAID: Readonly<Record<XmlReason, () => Message>> = {
    xml_doctype: messages.xmlDoctype,
    xml_entity: messages.xmlEntity,
    xml_no_root: messages.xmlNoRoot,
    xml: messages.xmlMalformed,
    xml_unwritable: messages.xmlUnwritable,
};
