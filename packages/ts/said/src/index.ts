/**
 * What was said to a person, before it is put into a language: a message's id with its typed
 * arguments, each marked as one its reader may see or not, and its English.
 *
 * The functions that make a package's messages are written by `lunarlight-catalog` from the
 * `messages/en.toml` of the Rust crate it is the twin of, and never by hand, so a package says a
 * thing in the crate's words under the crate's id. The Rust crate `lunarlight-said` answers the
 * same way.
 */

export {
    type Argument,
    type Decimal,
    type Instant,
    bytes,
    decimal,
    grouped,
    instant,
    lasted,
    lasting,
    list,
    listed,
    many,
    name,
    nested,
    one,
    phrase,
    sized,
    text,
    whole,
} from './argument.ts';
export { KindedError, kindsOf, saysOf } from './kinded.ts';
export {
    type Field,
    type Given,
    Message,
    Said,
    type Says,
    Sentence,
    messageOf,
    privately,
    publicly,
} from './said.ts';
export { debugQuoted as quoted } from '@nightworksio/lunarlight-shared';
