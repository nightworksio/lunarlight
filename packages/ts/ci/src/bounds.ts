// The variables each CI hands a job its ID token in, and the bounds a token is read within, as the
// Rust crate names them in its tables.

/** The most bytes an ID token is read in: a CI's is a kilobyte or two, with room for every claim. */
export const MOST_ID_TOKEN_BYTES: number = 16 * 1024;

/** The most bytes of a CI's answer to a request for a token that are read: the token, twice over. */
export const MOST_ID_TOKEN_ANSWER_BYTES: number = MOST_ID_TOKEN_BYTES * 2;

/** Where GitHub Actions takes a job's requests for ID tokens, set where the job is granted the token. */
export const GITHUB_REQUEST_URL = 'ACTIONS_ID_TOKEN_REQUEST_URL';

/** The token a job of GitHub Actions asks for ID tokens with. */
export const GITHUB_REQUEST_TOKEN = 'ACTIONS_ID_TOKEN_REQUEST_TOKEN';

/** Where Azure Pipelines takes a job's requests for ID tokens: its `System.OidcRequestUri`. */
export const AZURE_REQUEST_URL = 'SYSTEM_OIDCREQUESTURI';

/** The job's own access token in Azure Pipelines, given to a step only where it is mapped by this name. */
export const AZURE_ACCESS_TOKEN = 'SYSTEM_ACCESSTOKEN';

/** The service connection a task of Azure's, such as `AzureCLI@2`, sets for the script it runs. */
export const AZURE_SERVICE_CONNECTION = 'AZURESUBSCRIPTION_SERVICE_CONNECTION_ID';

/** The version of Azure DevOps' API a request for a token names. */
export const AZURE_API_VERSION = '7.1';

/** The variables CircleCI holds a job's token in, the newer first. */
export const CIRCLECI_TOKENS: readonly string[] = ['CIRCLE_OIDC_TOKEN_V2', 'CIRCLE_OIDC_TOKEN'];

/** The variable Bitbucket Pipelines holds a step's token in, set where the step says `oidc: true`. */
export const BITBUCKET_TOKEN = 'BITBUCKET_STEP_OIDC_TOKEN';
