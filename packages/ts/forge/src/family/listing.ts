/**
 * How a listing is asked for and read, for the packages of the forge's families of calls, which
 * list as the core does: it is no entry for an application, and what it holds may change with the
 * core.
 *
 * `pageSize` is how many items a page of a listing asks for, and `pageOf`, `sizedBy` and `stateOf`
 * how each forge asks for a page and for the open items alone; a `Listing` is made of a page
 * reader, of a weigher a poll reads back (`Listing.weighing`), or of a GraphQL connection
 * (`Listing.graphed`), whose shapes are here; `weighed`, `changed` and `changedAt` weigh an
 * item as a poll does.
 */

import type { Api } from '../api.ts';

export { changed, changedAt, type Page, type Weighed, weighed } from '../account.ts';
export { Stamped } from '@nightworksio/lunarlight-http';
export { type Reader } from '../flow.ts';
export { pageOf, sizedBy, stateOf } from '../forge.ts';
export {
    type End,
    type Graph,
    type Graphed,
    type PageReader,
    type Polling,
    type Read,
    type Weigher,
} from '../listing.ts';

/** How many items a page of a listing of `api`'s asks for, within its limits. */
export function pageSize(api: Api): number {
    return api.readWithin().pageOn(api.forge());
}
