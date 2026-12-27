// The methods of the protocol a server reads and writes, and the codes of its own that it refuses
// with, as the Rust crate's `method` module names them.

/** The request that begins a session. */
export const INITIALIZE = 'initialize';

/** The notification that a client is ready, after it was greeted. */
export const INITIALIZED = 'notifications/initialized';

/** The request either side answers with nothing, to show it is there. */
export const PING = 'ping';

/** The notification that a request is to be answered no more. */
export const CANCELLED = 'notifications/cancelled';

/** The notification of how far a request has come. */
export const PROGRESS = 'notifications/progress';

/** The request for a page of the tools. */
export const TOOLS_LIST = 'tools/list';

/** The request that calls a tool. */
export const TOOLS_CALL = 'tools/call';

/** The notification that the tools changed. */
export const TOOLS_CHANGED = 'notifications/tools/list_changed';

/** The request for a page of the resources. */
export const RESOURCES_LIST = 'resources/list';

/** The request for a page of the templates of resources. */
export const TEMPLATES_LIST = 'resources/templates/list';

/** The request that reads a resource. */
export const RESOURCES_READ = 'resources/read';

/** The notification that the resources changed. */
export const RESOURCES_CHANGED = 'notifications/resources/list_changed';

/** The request for a page of the prompts. */
export const PROMPTS_LIST = 'prompts/list';

/** The request for a prompt's messages. */
export const PROMPTS_GET = 'prompts/get';

/** The notification that the prompts changed. */
export const PROMPTS_CHANGED = 'notifications/prompts/list_changed';

/** The request for what a server speaks and offers, from `2026-07-28` on. */
export const DISCOVER = 'server/discover';

/** The member of a request's `_meta` that names the revision it speaks. */
export const PROTOCOL_VERSION = 'io.modelcontextprotocol/protocolVersion';

/** The member of a request's `_meta` that says what its client can do. */
export const CLIENT_CAPABILITIES = 'io.modelcontextprotocol/clientCapabilities';

/** The member of a result's `_meta` that says who the server is. */
export const SERVER_INFO = 'io.modelcontextprotocol/serverInfo';

/** The code of a request whose headers do not say what its body says. */
export const HEADER_MISMATCH = -32_020;

/** The code of a request that speaks a revision this server does not. */
export const UNSUPPORTED_VERSION = -32_022;

/**
 * The code of a resource that is not there, as the protocol names it in a session. From
 * `2026-07-28` on it is the code of invalid parameters.
 */
export const RESOURCE_NOT_FOUND = -32_002;

/**
 * The code of a request refused because the session holds as many unanswered as its limits take.
 * JSON-RPC leaves −32000 to −32099 to a server's own errors, and the protocol names none for this.
 * From `2026-07-28` on it is the code of an internal error, as the protocol asks a server to use
 * none of those near it.
 */
export const BUSY = -32_000;
