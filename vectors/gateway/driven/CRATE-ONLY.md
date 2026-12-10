# Answered by the crate alone

A driven session is one carried by `lunarlight_gateway::discord::Driven`
or `slack::Driven` over the sockets of `lunarlight-socket` and the
caller's clock and timer. Those ports are shapes of a Rust program: the
bindings and the PHP and TypeScript packages carry the sessions, which
`discord/` and `slack/` hold them to, and not the drivers, so they pass
over every vector below this directory.
