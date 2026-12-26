//! The methods of the protocol a server reads and writes, and the codes of
//! its own that it refuses with.

/// The request that begins a session.
pub const INITIALIZE: &str = "initialize";

/// The notification that a client is ready, after it was greeted.
pub const INITIALIZED: &str = "notifications/initialized";

/// The request either side answers with nothing, to show it is there.
pub const PING: &str = "ping";

/// The notification that a request is to be answered no more.
pub const CANCELLED: &str = "notifications/cancelled";

/// The notification of how far a request has come.
pub const PROGRESS: &str = "notifications/progress";

/// The request for a page of the tools.
pub const TOOLS_LIST: &str = "tools/list";

/// The request that calls a tool.
pub const TOOLS_CALL: &str = "tools/call";

/// The notification that the tools changed.
pub const TOOLS_CHANGED: &str = "notifications/tools/list_changed";

/// The request for a page of the resources.
pub const RESOURCES_LIST: &str = "resources/list";

/// The request for a page of the templates of resources.
pub const TEMPLATES_LIST: &str = "resources/templates/list";

/// The request that reads a resource.
pub const RESOURCES_READ: &str = "resources/read";

/// The notification that the resources changed.
pub const RESOURCES_CHANGED: &str = "notifications/resources/list_changed";

/// The request for a page of the prompts.
pub const PROMPTS_LIST: &str = "prompts/list";

/// The request for a prompt's messages.
pub const PROMPTS_GET: &str = "prompts/get";

/// The notification that the prompts changed.
pub const PROMPTS_CHANGED: &str = "notifications/prompts/list_changed";

/// The code of a resource that is not there, as the protocol names it.
pub const RESOURCE_NOT_FOUND: i64 = -32_002;

/// The code of a request refused because the session holds as many
/// unanswered as its limits take. JSON-RPC leaves −32000 to −32099 to a
/// server's own errors, and the protocol names none for this.
pub const BUSY: i64 = -32_000;
