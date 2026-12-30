// Package lunarlight is what every package of this module shares: the
// version they are released at, and the error each answers where no error
// of its component's own says what went wrong.
//
// The module is the engines of Lunarlight for Go: a package for each
// component, such as [github.com/nightworksio/lunarlight-go/redact], each
// over the same engine. The engine is the Rust crates built as one
// WebAssembly module that imports nothing, embedded in the module and run
// by wazero, a runtime written in Go. So a build needs no C toolchain
// (CGO_ENABLED=0 builds it), and runs wherever Go runs, on every GOOS and
// GOARCH, with the answers of the Rust crates, the PHP extension and the
// TypeScript packages to the vectors they share.
//
// The secret package is Go's own: a secret's value, which nothing prints,
// and the withholder. It crosses into the engine only where a component
// hands it to the code that uses it.
//
// # Errors
//
// A component refuses with an error of its own, such as redact's
// [github.com/nightworksio/lunarlight-go/redact.RuleError], whose Kind is
// the name every language shares. What no component names is an [*Error]
// of one of three kinds: [Request], what was handed over cannot be read;
// [Unanswered], the engine waited for an answer nobody is asked for, or the
// call's context was given up, whose error it matches as well; and
// [Fault], the engine broke off, which no input should make it do. A fault
// is never the caller's: it is reported, and the package goes on with an
// engine started afresh.
//
// # The engine
//
// The engine is compiled once, when a package first calls it, and runs one
// call at a time: what it holds, such as a redactor, lives in its memory,
// and every call reaches it there. A handle that holds such a thing is
// freed when the garbage collector finds it unreachable, or at once by its
// Close. Every call takes a context: one given up while the engine works
// breaks the engine off, as a fault does, and the next call starts it
// afresh.
package lunarlight
