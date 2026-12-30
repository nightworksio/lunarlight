/**
 * What a label of a domain name may hold, as the Rust crate `lunarlight-idna` reads it, over the
 * tables it reads at Unicode 17.0.0: a U-label and the U-label an A-label writes (IDNA2008, RFC
 * 5890 to 5893), the Bidi rule of a name, and whether UTS #46 gives a name of ASCII back as it is
 * written.
 *
 * It holds the checks and no mapping: a name a person typed, with capitals, wide forms or
 * characters UTS #46 writes as others, is not read here. Punycode and the grammar of a host's name
 * in ASCII are `shared`'.
 */

export { ACE, aLabel, ascii, bidiDomain, uLabel } from './label.ts';
export { keptAsAscii } from './uts46.ts';

/** The version of Unicode every table is read at. */
export const UNICODE = '17.0.0';
