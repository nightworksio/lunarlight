# The `schedule` vectors

What `input` and `expect.ok` hold is written in the head of
`crates/lunarlight-schedule/tests/vectors.rs`. The format around them is in
[`vectors/README.md`](../README.md).

The zones of these vectors, and of `vectors/ical/`, were written from the
IANA time zone database's release 2026f: the one the crate `jiff-tzdb`
1.0.0 bundles, which the Rust tests read. A twin reads the runtime's own
release, through `Intl`. One older than 2026f can answer otherwise of a
zone whose rules changed since: `packages/ts/tools/runtime.test.ts` names
those zones, and fails where a vector names one.

When `jiff-tzdb` in `Cargo.lock` is raised, its release is written here
and in that test, which holds the two to each other, with the zones the
release changed.
