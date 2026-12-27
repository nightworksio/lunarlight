// Why an XML file is not read, or a value not written into one.

import type { Message } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** How deep the elements of a file may be nested. */
export const XML_MOST_DEPTH = 128;

/**
 * Why an XML file is refused, by the word every language uses: `doctype` for a document type, which
 * is never read; `entity` for a reference to one that is not of the five XML defines; `too_deep` for
 * elements nested past {@link XML_MOST_DEPTH}; `no_root` for a file with no element; `xml` for one
 * that is not XML; and `unwritable` for a value with a character no spelling makes XML.
 */
export type XmlReason = 'doctype' | 'entity' | 'too_deep' | 'no_root' | 'xml' | 'unwritable';

/** What each reason says, as the Rust crate's `xml::Reason` says it. */
export const XML_SAID: Readonly<Record<XmlReason, () => Message>> = {
    doctype: messages.xmlDoctype,
    entity: messages.xmlEntity,
    too_deep: messages.xmlTooDeep,
    no_root: messages.xmlNoRoot,
    xml: messages.xmlMalformed,
    unwritable: messages.xmlUnwritable,
};
