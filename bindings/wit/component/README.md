# lunarlight-wit-component

The engines of Lunarlight as a WebAssembly component, built: the world
`lunarlight-wit` implements, exported.

This is the crate a host runs. `lunarlight-wit` holds the glue between
the world and the bridge, and forbids `unsafe`. The code wit-bindgen
writes for an export holds `unsafe`, so it is written here, in a crate
that holds nothing else.

One function is exported by hand: `secret.expose`, whose answer is
written over with zeros once the host has read it. wit-bindgen's export
would free it with the credential still in the component's memory.

```sh
cargo build --release -p lunarlight-wit-component --target wasm32-wasip2
```

The component is `lunarlight_wit_component.wasm`. It exists on
`wasm32-wasip2` alone: anywhere else this crate is empty, so a workspace
that names it builds.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
