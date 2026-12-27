// Package egress judges where a connection may be made, by a policy,
// before it is made, with the engine of the Rust crate lunarlight-egress:
// a dial to a host and a port, and a WebSocket's handshake, each looked up
// through the caller's resolver and held to the addresses it may lead to.
//
// A refusal is a [*RefusedError], by the kind every language shares: the
// dial's own, `host` or `port`, or what the policy refuses it for,
// `nameless`, `addressed`, `unresolved`, `nowhere`, `internal`,
// `special_use`, `one_label`, `unlisted`, `cleartext`, `own` or, where a
// secret it carries is bound to other hosts, `misdirected`.
package egress
