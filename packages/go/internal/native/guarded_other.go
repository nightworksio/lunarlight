//go:build !unix

package native

import "io/fs"

// unjudged is why a directory cannot be judged on this system: Go does not
// tell who may write one here.
var unjudged = ErrUnjudged

// isGuarded answers no, as nobody may be known here to be kept out.
func isGuarded(fs.FileInfo, bool) bool { return false }
