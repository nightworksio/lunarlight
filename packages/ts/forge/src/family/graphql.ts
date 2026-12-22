/**
 * A forge's GraphQL API, for the packages of the forge's families of calls, which ask it as the
 * core does: it is no entry for an application, and what it holds may change with the core.
 *
 * `graphqlRequest` asks a query at the API's GraphQL `endpoint`, and `sealedGraphqlRequest` a
 * mutation of what a file holds, its body sealed; `data`, `found` and `aliased` read its data as
 * the core's own queries do, an error that says a thing is not there read as none;
 * `kindOf` names an error's kind and `limited` tells the rate limit's errors from others;
 * `connectionIn` and `graphedOf` read a page of a connection; `compact` writes a node as its JSON,
 * `worded` reads a tag's message, and `GITLAB_PROJECT` and `globalNumber` read GitLab's global id
 * of a project.
 */

export { compact } from '../compact.ts';
export {
    type Connection,
    GITLAB_PROJECT,
    aliased,
    connectionIn,
    data,
    endpoint,
    found,
    globalNumber,
    graphedOf,
    graphqlRequest,
    kindOf,
    limited,
    sealedGraphqlRequest,
} from '../graphql.ts';
export { worded } from '../tag.ts';
