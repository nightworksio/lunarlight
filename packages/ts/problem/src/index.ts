/**
 * A problem that says what happened, what it means and what to do about it.
 *
 * An error that only names itself sends its reader to the source code. A {@link Problem} cannot be
 * made without its three explanations, so one that explains nothing does not exist. Its code comes
 * from a registry the calling project declares with {@link codes}: nothing here registers a code, so
 * no project's code space is decided here.
 *
 * As JSON a problem is an RFC 9457 problem document, and {@link respond} answers a request with one.
 * Its technical detail passes through {@link withheld}, which keeps a credential out of it, as does
 * everything an operator is shown. The Rust crate `lunarlight-problem` and the PHP package answer
 * the same way.
 */

export {
    Code,
    type Codes,
    type Declaration,
    type Declared,
    codes,
    explained,
    uri,
} from './code.ts';
export { type Document, type Explain, PROBLEM, Problem, respond } from './problem.ts';
export { type Retry, STANDARD, again, s, said } from './retry.ts';
export { isSecret, login } from './names.ts';
export {
    REDACTED,
    Withholder,
    withheld,
    withheldBy,
    withheldText,
    withoutCredentials,
    withoutQuery,
} from './withheld.ts';
