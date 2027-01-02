//go:build unix

package native

import (
	"io/fs"
	"os"
	"syscall"
)

// unjudged is why a directory cannot be judged on this system: nothing, as
// a Unix tells who may write one.
var unjudged error

// isGuarded answers whether the user of the process, or root, owns what info
// is of, and nobody else may write it. A directory above the one that is
// asked about may be open to others where it is sticky, as /tmp is: nobody
// puts another in place of what is not theirs there.
func isGuarded(info fs.FileInfo, above bool) bool {
	owner, known := info.Sys().(*syscall.Stat_t)
	if !known || owner.Uid != 0 && int(owner.Uid) != os.Geteuid() {
		return false
	}
	return info.Mode().Perm()&0o022 == 0 || above && info.Mode()&fs.ModeSticky != 0
}
