#!/usr/bin/env bash
# Runs a command whose tests are each held to a bound of memory.
#
#   bounded.sh <command> [<argument>...]
#
# A mutant can make a test allocate without end, as a loop that pushes a
# string a turn and never stops. Unbounded, the test takes the machine's
# memory until nextest's timeout ends it, and a hosted runner starved of
# memory stops answering: a runner that is lost uploads nothing, so every
# mutant of its shard goes unreported. Bounded, the allocation fails, the
# test aborts, and cargo-mutants counts the mutant caught, as it is: the
# code it made does not do what its tests ask.
#
# The bound is prlimit's `--data`, RLIMIT_DATA: the memory a process can
# write, which is what a runaway allocation grows. `ulimit -v`, RLIMIT_AS,
# would count the address space a process only reserves as well, which a
# thread's allocator arena and a JavaScript or WebAssembly runtime reserve
# far beyond what they use. A limit is each process's own, inherited by
# value, so prlimit is made cargo's runner of the host's target,
# CARGO_TARGET_<HOST>_RUNNER: cargo and nextest start each test binary
# through it, and nothing of the build. nextest runs a test to a process,
# so each test has the bound to itself; `cargo test` runs a binary's tests
# in one.
#
# MUTANTS_MEMORY is the bound in bytes, or `unlimited`; 2 GiB by default.
# The largest a test of Lunarlight's reads is tens of MiB, and a hosted
# runner's 16 GB holds four tests at the bound, one to each of its
# processors, which is as many as nextest runs at once. The unmutated
# baseline runs under the bound too, so a bound that a sound test exceeds
# fails every shard's baseline rather than pass a mutant.
#
# Where prlimit is missing, as on macOS, or a runner of the host's target
# is set in the environment already, the command runs unbounded, saying so.
set -euo pipefail

[[ "$#" -gt 0 ]] || { echo "usage: bounded.sh <command> [<argument>...]" >&2; exit 2; }

memory="${MUTANTS_MEMORY:-2147483648}"
host="$(rustc -vV 2>/dev/null | sed -n 's/^host: //p' || true)"
runner="CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<"$host")_RUNNER"
if ! command -v prlimit >/dev/null; then
  echo "bounded: prlimit is missing, so the tests' memory is unbounded" >&2
elif [[ -z "$host" ]]; then
  echo "bounded: rustc names no host, so the tests' memory is unbounded" >&2
elif [[ -n "${!runner:-}" ]]; then
  echo "bounded: ${runner} is set already, so the tests' memory is unbounded" >&2
else
  export "${runner}=prlimit --data=${memory} --"
fi
exec "$@"
