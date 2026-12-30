/**
 * The standard identifiers a business is given or asked for, each read by its issuer's rule and
 * written in its normal form, as the Rust crate `lunarlight-ident` reads and writes them: GTINs,
 * IBANs, EU VAT numbers, Dutch Chamber of Commerce numbers, Dutch postcodes and phone numbers in
 * E.164's international form, two of the sums they are checked by, the 11-test and MOD 97-10, and
 * the calendar a birth date is held to, and the grammar of an email address's local part that
 * `schema`, `mail` and `prose` read an address by. The shared vectors in `vectors/ident` hold both to that.
 */

export { ATEXT, type Characters, HIDDEN, beyondAscii, dotAtom, hides } from './email.ts';
export { IdentError, KINDS, type Kind, SCHEMES, type Scheme, called, says } from './error.ts';
export { GTIN_LENGTHS, Gtin, RESTRICTED, type Restricted } from './gtin.ts';
export { IBAN_LENGTHS, Iban } from './iban.ts';
export { Kvk } from './kvk.ts';
export {
    Dialling,
    EXIT,
    LEAST_PHONE_DIGITS,
    MOST_PHONE_DIGITS,
    MOST_PREFIX_DIGITS,
    PHONE_SEPARATORS,
    Phone,
    TRUNK,
    TRUNK_DIGIT,
} from './phone.ts';
export { POSTCODE_UNISSUED, Postcode } from './postcode.ts';
export { MOST_BYTES, SEPARATORS, SPACES, elevenTest, mod97And10, realDate } from './text.ts';
export { COUNTRIES, type Country, Vat, countryOfIso, countryOfPrefix, isoOf } from './vat.ts';
