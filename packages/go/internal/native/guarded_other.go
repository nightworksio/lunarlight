//go:build !unix

package native

import "io/fs"

// judges is whether who may write a directory is read on this system: Go
// does not tell it here.
const judges = false

// isGuarded answers no, as nobody may be known here to be kept out.
func isGuarded(fs.FileInfo, bool) bool { return false }
