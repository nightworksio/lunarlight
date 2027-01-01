//go:build unix

package native

import (
	"io/fs"
	"os"
	"syscall"
	"testing"
)

// ownedBy is a file of another owner, or of one that is not told.
type ownedBy struct {
	fs.FileInfo
	owner any
}

// Sys is who owns it.
func (o ownedBy) Sys() any { return o.owner }

func TestWhatAnotherUserOwnsIsNotGuarded(t *testing.T) {
	info, err := os.Lstat(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	own := uint32(os.Geteuid())
	for name, one := range map[string]struct {
		owner any
		held  bool
	}{
		"the user":     {&syscall.Stat_t{Uid: own}, true},
		"root":         {&syscall.Stat_t{Uid: 0}, true},
		"another":      {&syscall.Stat_t{Uid: own + 1}, false},
		"nobody known": {nil, false},
	} {
		if held := isGuarded(ownedBy{FileInfo: info, owner: one.owner}, false); held != one.held {
			t.Errorf("a file of %s is guarded: %v", name, held)
		}
	}
}
