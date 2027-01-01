/**
 * What an answer is held to, for the packages of the forge's families of calls, which refuse an
 * answer as the core does: it is no entry for an application, and what it holds may change with
 * the core.
 *
 * `checked` and `checkedBody` refuse an answer as the forge's, `written` a write's, and `refused`
 * is the refusal of any other; `saidIn` is what an answer's body says, `kept` keeps what a forge
 * said as a refusal keeps it, `reasonUnanswered` is what an error says where nothing answered,
 * `declined` is a refusal a forge writes in a success's body, and
 * `limitedInBody` and `tellsLimit` tell the rate limit's from others.
 */

export {
    checked,
    checkedBody,
    declined,
    kept,
    limitedInBody,
    refused,
    saidIn,
    tellsLimit,
    written,
} from '../answer.ts';
export { reasonUnanswered } from '../messages.ts';
