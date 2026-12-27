// Package engine starts the engine every package of the module shares
// before one of them needs it, and keeps its machine code between runs.
//
// Neither is needed: a package that finds no engine starts it. That is work
// for each core, once in a process, and whoever calls first waits for it. A
// server calls [Start] while it starts, so that its first request does not
// wait. A program that runs often and briefly names a directory with
// [CacheIn], and reads there what an earlier run compiled.
//
//	if err := engine.CacheIn(directory); err != nil {
//		return err
//	}
//	if err := engine.Start(); err != nil {
//		return err
//	}
package engine

import "github.com/nightworksio/lunarlight-go/internal/native"

// ErrStarted is the error of [CacheIn] once the engine has started, which
// the first call of any package does.
var ErrStarted = native.ErrStarted

// ErrNoDirectory is the error of [CacheIn] for an empty path.
var ErrNoDirectory = native.ErrNoDirectory

// ErrUnjudged is the error of [CacheIn] on a system where it cannot read who
// may write a directory, such as Windows. [CacheInUnchecked] is for there.
var ErrUnjudged = native.ErrUnjudged

// UnguardedError is the error of [CacheIn] for a directory that another user
// could write, or put another in place of: its Path is the directory itself,
// one above it, or what stands in it.
type UnguardedError = native.UnguardedError

// Start starts the engine, where nothing has yet, and answers once it can be
// called. A package that is called meanwhile waits for it, so a program may
// run it in a goroutine of its own.
func Start() error { return native.Start() }

// CacheIn keeps the engine's machine code in dir, which is made where it is
// missing, and reads it there at the next start. It is called before the
// engine starts, and answers [ErrStarted] after that.
//
// What dir holds is run by the process, so whoever may write there decides
// what the process does. Name a directory that belongs to the user the
// process runs as, or to root, and that nobody else may write, nor any
// directory above it. CacheIn refuses another with an [*UnguardedError], as
// far as the permissions of a Unix tell, and asks once more right before the
// engine reads it. It does not see an access control list that lets somebody
// else write: whoever sets one answers for it. Where the system does not
// tell who may write a directory, it answers [ErrUnjudged] and keeps no
// cache.
//
// A file that was damaged is found by its digest, removed and compiled
// again. The digest stands beside the file, so it says nothing against
// somebody who may write there. wazero opens the file itself, after its
// digest is read, so a file changed between the two is run as it is then:
// the rule of the directory is what keeps it, and not the digest. Where the
// cache fails in any way once the engine starts, the engine is compiled
// without it, and nothing says so but the time it takes.
//
// Each version of the module keeps its own files, near 25 MB, and removes no
// other's. The directory may be emptied at any time.
func CacheIn(dir string) error { return native.CacheIn(dir) }

// CacheInUnchecked is [CacheIn] for a directory whose rights nobody reads:
// it takes the directory as it is, on every system.
//
// Whoever calls it vouches that no other user may write the directory, what
// stands in it or a directory above it, nor will be let to while the program
// is in use. Where that is not so, another user can have the process run
// what they like. On a Unix, call [CacheIn], which reads it.
func CacheInUnchecked(dir string) error { return native.CacheInUnchecked(dir) }
