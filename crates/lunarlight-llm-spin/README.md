# lunarlight-llm-spin

Layer 2, engines, runtime adapter: `lunarlight-llm`'s `Infer` port over
the models Spin runs, through its `llm` interface.

`SpinLlm` is an `Infer` over `fermyon:spin/llm@2.0.0`'s `infer`. It
hands the interface the model and the one prompt an `Inference` holds,
with the most tokens and the ask's temperature.

The text the model generated is read with `Inference::read_counted`,
with the tokens Spin counts apart, and an error the interface returns
with `Inference::failed`: the answer is held to the schema in
`lunarlight-llm`, as a provider's is over HTTP.

The rest of what the interface takes, how the next token is drawn, is a
`Sampling`, Spin's own unless the caller sets another.

`SpinLlm` exists on `wasm32-wasip2`, in a component Spin runs: anywhere
else this crate holds the `Sampling` alone. The interface answers before
its call returns, so the port's future is answered when it is first
polled, and a component that runs no executor polls it once.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
