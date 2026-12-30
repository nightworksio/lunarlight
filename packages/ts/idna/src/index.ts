/**
 * A domain name in any script as IDNA reads it, as the Rust crate `lunarlight-idna` reads it, over
 * the tables it reads at Unicode 17.0.0: a U-label and the U-label an A-label writes (IDNA2008, RFC
 * 5890 to 5893), the Bidi rule of a name, a name a person typed read by UTS #46 as a browser reads
 * a URL's host, and whether UTS #46 gives a name of ASCII back as it is written.
 *
 * Punycode and the grammar of a host's name in ASCII are `shared`'.
 */

export { IdnaError, KINDS, type Kind, says } from './error.ts';
export { ACE, aLabel, ascii, bidiDomain, uLabel } from './label.ts';
export {
    keptAsAscii,
    MOST_LABEL_CHARACTERS,
    OPTIONS,
    type Options,
    STRICT,
    toAscii,
    toUnicode,
} from './uts46.ts';

/** The version of Unicode every table is read at, `unicode`'s. */
export { UNICODE } from '@nightworksio/lunarlight-unicode';
