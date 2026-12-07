// HTTP read as the Rust crate `lunarlight-http` reads it: an HTTP date, the wait a `Retry-After`
// asks for, whether a response refuses for a rate limit and for how long, a structured field's
// dictionary, a host name, a base a credential may be sent below, and a reference resolved
// against a base.

export { Base, BaseError, type BaseFault, type Plain, originOf } from './base.ts';
export { httpDate } from './date.ts';
export {
    HostName,
    HostNameError,
    type HostNameFault,
    MOST_BYTES,
    MOST_LABEL_BYTES,
    numeric,
} from './host.ts';
export { type Parts, resolve, split } from './reference.ts';
export {
    type HttpResponse,
    headerOf,
    rateLimitWait,
    rateLimited,
    retryAfterOf,
    succeeded,
} from './response.ts';
export { type Headers, header, retryAfter } from './retry.ts';
export {
    type Bare,
    type Dictionary,
    type InnerList,
    type Item,
    type Member,
    type Parameters,
    StructuredError,
    dictionary,
} from './structured.ts';
