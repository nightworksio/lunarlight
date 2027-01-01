/**
 * The CI run's own OIDC ID token, from what its CI hands the job, and JSON on one line of its
 * log, as the Rust crate `lunarlight-ci` has them: the same requests, the same tokens, the same
 * refusals by the same names and the same lines.
 *
 * - {@link idToken} reads which way the job's CI hands it its token from the variables the caller
 *   hands over, never the environment itself: held in a variable on GitLab CI, which the job's
 *   `id_tokens` names, on CircleCI and on Bitbucket Pipelines, or the {@link Asking} request that GitHub Actions (and
 *   Forgejo and Gitea where their runner sets the same variables) and Azure Pipelines answer, a
 *   flow of one request.
 * - The token is a `Secret`, checked to be a JWT of at most {@link MOST_ID_TOKEN_BYTES} whose claims
 *   are a JSON object and, where an audience is asked, to name it; the `oauth` package takes it as a
 *   client assertion or a token exchange's subject, for a cloud that trusts the CI in place of a
 *   stored key.
 * - Each refusal is an {@link IdTokenError} whose kind is the same in every language. No token, no
 *   request token and no URL asked is shown by a request printed or quoted by an error.
 * - {@link inertJson} writes JSON on one line of a log that no runner reads as a command, which
 *   every JSON reader reads back as the same value, each number as it was written.
 * - The rest of what a job writes to its log, its outputs and its summary, each a string worked out
 *   in a few microseconds on every line: {@link annotation}, a workflow command no text in it can
 *   end; {@link masks}, the commands that hide a secret; {@link output}, a step's output in a
 *   heredoc no value ends, or an {@link OutputError}; {@link inert}, {@link continuing} and
 *   {@link LogLine}, text that starts no command of any runner; {@link inline}, text a summary
 *   quotes that is no markup; and {@link summary}, a summary kept within {@link MOST_STEP_SUMMARY_BYTES}.
 */

export {
    AZURE_ACCESS_TOKEN,
    AZURE_API_VERSION,
    AZURE_REQUEST_URL,
    AZURE_SERVICE_CONNECTION,
    BITBUCKET_TOKEN,
    CIRCLECI_TOKENS,
    GITHUB_REQUEST_TOKEN,
    GITHUB_REQUEST_URL,
    MOST_ID_TOKEN_ANSWER_BYTES,
    MOST_ID_TOKEN_BYTES,
} from './bounds.ts';
export { CIS, type Ci, type Variables, detect, title, variable } from './ci.ts';
export {
    type Level,
    OUTPUT_KINDS,
    OutputError,
    type OutputKind,
    type Placed,
    annotation,
    escapeMessage,
    escapeProperty,
    masks,
    output,
} from './command.ts';
export { ID_TOKEN_KINDS, IdTokenError, type IdTokenKind } from './error.ts';
export { type Ask, Asking, idToken, unreachable } from './id-token.ts';
export { inertJson } from './json.ts';
export { LogLine, continuing, inert } from './log.ts';
export { type LeftOut, MOST_STEP_SUMMARY_BYTES, inline, summary } from './summary.ts';
