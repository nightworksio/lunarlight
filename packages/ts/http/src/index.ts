// What a response says, read as the Rust crate `lunarlight-http` reads it: an HTTP date, the wait
// a `Retry-After` asks for, and a structured field's dictionary.

export { httpDate } from './date.ts';
export { type HttpResponse, headerOf, retryAfterOf, succeeded } from './response.ts';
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
