/**
 * A caller's own queries of GitHub's and GitLab's GraphQL APIs, past those
 * `@nightworksio/lunarlight-forge` asks for its own calls, as the Rust crate `lunarlight-forge`
 * holds them, answering the shared vectors of `vectors/forge/` whose calls are these alike:
 *
 * - {@link graphql} and {@link graphqlMutation} ask a query or a mutation a caller writes, as a
 *   {@link Querying} flow, which finds what the forge {@link Answered}: its data, kept beside the
 *   errors it lists, each {@link Unresolved} with the {@link PathPart}s of the field it is of, and
 *   GitHub's {@link RateLimit} where the query asks {@link GRAPHQL_RATE_LIMIT_FIELD}. An answer of
 *   no data is refused by its errors, and the rate limit's refuses a query whatever came with it.
 * - {@link connection} lists a connection of such a query page by page, by the cursor each page
 *   ends at, `$first` held by {@link graphqlFirst} to {@link MOST_GRAPHQL_FIRST}.
 * - {@link texts} reads many files, each a {@link FileAt} a reference, in one query of
 *   {@link MOST_TEXTS} at most, as a {@link ReadingTexts} flow, which finds the bytes of each the
 *   answer holds whole as text, and none of any other, for the caller to read through REST.
 * - {@link readFiles} reads many files at one commit, each with the revision a write names to
 *   replace it, as a {@link ReadingFiles} flow: on GitHub in one query, and what it does not hold
 *   whole, and every file elsewhere, through REST. What is no file, or is too long to read, is found
 *   of its own path, as a {@link FileRead}, and keeps no other from being read.
 * - {@link commitFilesGraphed} writes a change of files on a GitHub branch as one commit in two
 *   requests, as a {@link CommittingGraphed} flow: a query of the head and each file at it, and a
 *   mutation that moves the branch from that head alone.
 * - {@link commitAt} writes {@link Files} as a caller that knows the head of a GitHub branch leaves
 *   them, no revision named and no bound on how many, in one request, as a {@link CommittingAt}
 *   flow; and {@link replaceTree} replaces the branch's whole tree with them, as a
 *   {@link Replacing} flow. Each moves the branch from that head alone. {@link foundBranch} makes a
 *   branch with no history of them, as a {@link Founding} flow.
 * - {@link batch} asks several repositories, each a {@link Member}, for their newest releases and,
 *   on GitHub, tags in one query, in {@link Fields} light or full, and finds each {@link Watched},
 *   none, or {@link Unresolved} where GitHub refuses the token that one alone, a query held to the {@link MOST_GRAPHQL_NODES} GitHub answers.
 * - {@link tagsNewestFirst} lists a repository's tags the newest first, GitHub's by when each one's
 *   commit was committed, so that a poll of them stops at a name it knows.
 *
 * Each is a free function of the core's `Api` or `Repository`, asked at the GraphQL endpoint it
 * names with its token, and a flow of the core's kind, which any HTTP client drives. Forgejo has no
 * GraphQL API.
 */

export { type Fields, type Found, type Member, Batch, Watched, batch } from './batch.ts';
export {
    MOST_GRAPHQL_FIRST,
    MOST_GRAPHQL_NODES,
    GRAPHQL_RATE_LIMIT_FIELD,
    type PathPart,
    type Variables,
    Answered,
    Querying,
    RateLimit,
    Unresolved,
    connection,
    graphql,
    graphqlFirst,
    graphqlMutation,
} from './query.ts';
export { CommittingGraphed, commitFilesGraphed } from './commit.ts';
export {
    CommittingAt,
    Files,
    Founding,
    MOST_INLINE_TEXT,
    MOST_TREE_ENTRIES,
    MOST_TREE_TEXT,
    Replacing,
    commitAt,
    foundBranch,
    replaceTree,
} from './known.ts';
export { tagsNewestFirst } from './tags.ts';
export { type FileRead, ReadingFiles, readFiles } from './many.ts';
export { FileAt, MOST_TEXTS, ReadingTexts, texts } from './texts.ts';
