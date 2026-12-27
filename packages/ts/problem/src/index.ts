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
 * everything an operator is shown. The Rust crate `lunarlight-problem` answers the same way.
 */

export {
    type Came,
    Remedy,
    type RemedyDocument,
    type Say,
    type State,
    Step,
    type StepDocument,
    type Stepped,
} from './beside.ts';
export {
    Code,
    type Codes,
    type Declaration,
    type Declared,
    FAILURE,
    type Severity,
    codes,
    exitsWith,
    explained,
    meansSomething,
    uri,
} from './code.ts';
export {
    type Beside,
    type Document,
    type Explain,
    PROBLEM,
    Problem,
    RFC_9457,
    Repeated,
    type Sentences,
    type Wire,
    folded,
    respond,
} from './problem.ts';
export {
    MOST_MEMBERS,
    MOST_MEMBER_BYTES,
    MOST_MEMBER_DEPTH,
    MOST_MEMBER_NAME,
    type Member,
    MemberError,
    type MemberRefused,
} from './member.ts';
export { FIRST_RETRY, Retry, s, stillFailing } from './tried.ts';
export {
    REDACTED,
    Withholder,
    isSecret,
    login,
    withheld,
    withheldBy,
    withheldText,
    withoutCredentials,
    withoutQuery,
} from '@nightworksio/lunarlight-secret';
