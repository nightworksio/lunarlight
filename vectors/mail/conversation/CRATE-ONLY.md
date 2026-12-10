# Answered by the crate alone

A conversation is a dialogue carried over a connection by
`lunarlight_mail::deliver`, through the ports of `lunarlight-socket` and
on the caller's clock and timer. Those ports are shapes of a Rust program:
the bindings and the PHP and TypeScript packages carry the dialogue, which
`dialogue/` holds them to, and not the driver, so they pass over every
vector below this directory.
