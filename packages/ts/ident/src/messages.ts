// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A GTIN is the number under a barcode. It ends the first half of `refused`.
 *
 * `ident.scheme.gtin`
 */
export function schemeGtin(): said.Message {
    return new said.Message('ident.scheme.gtin', 'a GTIN');
}

/**
 * An IBAN is the number of a bank account. It ends the first half of `refused`.
 *
 * `ident.scheme.iban`
 */
export function schemeIban(): said.Message {
    return new said.Message('ident.scheme.iban', 'an IBAN');
}

/**
 * A VAT number is the one a business pays its tax under. It ends the first half of `refused`.
 *
 * `ident.scheme.vat`
 */
export function schemeVat(): said.Message {
    return new said.Message('ident.scheme.vat', 'an EU VAT number');
}

/**
 * A `KvK` number is given by the Dutch Chamber of Commerce. It ends the first half of `refused`.
 *
 * `ident.scheme.kvk`
 */
export function schemeKvk(): said.Message {
    return new said.Message('ident.scheme.kvk', 'a KvK number');
}

/**
 * A postcode is a part of an address. It ends the first half of `refused`.
 *
 * `ident.scheme.postcode`
 */
export function schemePostcode(): said.Message {
    return new said.Message('ident.scheme.postcode', 'a Dutch postcode');
}

/**
 * It ends the first half of `refused`.
 *
 * `ident.scheme.phone`
 */
export function schemePhone(): said.Message {
    return new said.Message('ident.scheme.phone', 'a phone number');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
 *
 * `ident.kind.too_long`
 */
export function kindTooLong(): said.Message {
    return new said.Message('ident.kind.too_long', 'the text is longer than any is written');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
 *
 * `ident.kind.character`
 */
export function kindCharacter(): said.Message {
    return new said.Message('ident.kind.character', 'it holds a character none is written with');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
 *
 * `ident.kind.empty`
 */
export function kindEmpty(): said.Message {
    return new said.Message('ident.kind.empty', 'it holds nothing but spaces and separators');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. Some begin with the letters of a country.
 *
 * `ident.kind.country`
 */
export function kindCountry(): said.Message {
    return new said.Message('ident.kind.country', "its country's code is not one that has them");
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
 *
 * `ident.kind.length`
 */
export function kindLength(): said.Message {
    return new said.Message('ident.kind.length', 'it has more or fewer characters than one has');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. A letter is where a digit goes, say.
 *
 * `ident.kind.form`
 */
export function kindForm(): said.Message {
    return new said.Message('ident.kind.form', 'a character is not of the kind its place takes');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. It is written as one, and no such one exists.
 *
 * `ident.kind.unissued`
 */
export function kindUnissued(): said.Message {
    return new said.Message('ident.kind.unissued', 'a part of it is one that is never given out');
}

/**
 * An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. Check digits are worked out from the others, so that a mistake is seen.
 *
 * `ident.kind.check`
 */
export function kindCheck(): said.Message {
    return new said.Message('ident.kind.check', 'its check digits do not hold');
}

/**
 * It is said of a phone number; one in international form begins with a plus sign.
 *
 * `ident.kind.national`
 */
export function kindNational(): said.Message {
    return new said.Message('ident.kind.national', 'it is not written in international form, and is no national number where it is read');
}

/**
 * What it is not is one of the messages under `scheme`, and why one of those under `kind`.
 *
 * `ident.refused`
 */
export function refused(scheme: said.Message, fault: said.Message): said.Message {
    return new said.Message('ident.refused', `not ${scheme.english}: ${fault.english}`, [
        said.publicly('scheme', said.nested(scheme.said)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}
