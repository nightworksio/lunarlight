// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A label is a part of a domain name between two dots. */
export function nameDisallowed(): said.Message {
    return new said.Message('idna.name.disallowed', 'a label holds a character no label may hold');
}

/** A label is a part of a domain name between two dots. Punycode writes a label of any script in plain letters, after `xn--`. */
export function namePunycode(): said.Message {
    return new said.Message('idna.name.punycode', 'a label that starts with xn-- writes no label in Punycode');
}

/** A label is a part of a domain name between two dots. */
export function nameHyphen(): said.Message {
    return new said.Message('idna.name.hyphen', "a label's hyphens are where no label holds them");
}

/** A label is a part of a domain name between two dots. A combining mark is put on the character before it, as an accent. */
export function nameMark(): said.Message {
    return new said.Message('idna.name.mark', 'a label begins with a combining mark');
}

/** A label is a part of a domain name between two dots. The form is one of the ways Unicode writes the same text. */
export function nameNormalization(): said.Message {
    return new said.Message('idna.name.normalization', 'a label is not in Normalization Form C');
}

/** A label is a part of a domain name between two dots. A joiner is an invisible character that joins or parts two letters. */
export function nameJoiner(): said.Message {
    return new said.Message('idna.name.joiner', 'a joiner is where its rule does not take it');
}

/** A label is a part of a domain name between two dots. The Bidi rule says how scripts of two directions may be mixed. */
export function nameBidi(): said.Message {
    return new said.Message('idna.name.bidi', 'a label of a name written right to left breaks the Bidi rule');
}

/** A label is a part of a domain name between two dots. STD3 is a standard that allows letters, digits and hyphens. */
export function nameStd3(): said.Message {
    return new said.Message('idna.name.std3', 'a label holds ASCII that STD3 does not take');
}

/** A label is a part of a domain name between two dots. DNS is the system that looks names up. */
export function nameLength(): said.Message {
    return new said.Message('idna.name.length', 'the name or a label is longer or shorter than DNS takes');
}

/** A label is a part of a domain name between two dots. */
export function nameTooLong(): said.Message {
    return new said.Message('idna.name.too_long', 'a label holds more characters than are read');
}
