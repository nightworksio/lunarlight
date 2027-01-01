# Answered by the crate alone

A session is `lunarlight_socket::Session`: one side of a WebSocket after its
handshake, for whoever reads and writes its bytes. The extension opens its
WebSocket over the same session, inside `lunarlight-egress-tokio`, and hands
PHP no bytes to write.

The TypeScript package carries a WebSocket's frames and
no connection, as a Worker's `WebSocket` is the host's, and the host answers
its pings and its closes. So neither has a session a case could be asked of,
and each answers the frames under `frames/` and `write/`.
