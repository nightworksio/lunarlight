/**
 * The calls of administration and owners on GitHub, GitLab and Forgejo, past those of
 * `@nightworksio/lunarlight-forge`, as the Rust crate `lunarlight-forge` holds them, answering the
 * shared vectors of `vectors/forge/` whose calls are this family's alike. Each is a free function
 * of the core's `Repository`, `Owner` or `Api`, and a flow of the core's kind, which any HTTP
 * client drives.
 */

export * from './actions-secret.ts';
export * from './admin.ts';
export * from './apps.ts';
export * from './hook.ts';
export * from './identity.ts';
export * from './login.ts';
export * from './namespace.ts';
export * from './owned.ts';
export * from './permission.ts';
export * from './scopes.ts';
export * from './team.ts';
