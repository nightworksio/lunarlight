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

/** The code of a resource that is not there, as the protocol names it. */
export const RESOURCE_NOT_FOUND = -32_002;

/**
 * The code of a request refused because the session holds as many unanswered as its limits take.
 * JSON-RPC leaves −32000 to −32099 to a server's own errors, and the protocol names none for this.
 */
export const BUSY = -32_000;
