# Answered by the crate alone

A driven session is one carried by `lunarlight_gateway::discord::Driven`
or `slack::Driven` over the sockets of `lunarlight-socket` and the
caller's clock and timer. Those ports are shapes of a Rust program: the
TypeScript package carries the sessions, which `discord/` and `slack/`
hold it to, and not the drivers, so it passes over every vector below
this directory.
