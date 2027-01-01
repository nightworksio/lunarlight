package native

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestAPathThatIsRefusedIsNamed(t *testing.T) {
	refused := (&UnguardedError{Path: "/shared/cache"}).Error()
	if refused != "/shared/cache is a link, or can be written by another user, and what a cache holds is run" {
		t.Fatalf("the refusal says %q", refused)
	}
}

func TestACacheIsNotKeptWhereNoDirectoryCanBeMade(t *testing.T) {
	gone := filepath.Join(t.TempDir(), "gone")
	if err := os.Mkdir(gone, 0o700); err != nil {
		t.Fatal(err)
	}
	unstarted(t)
	t.Chdir(gone)
	if err := os.Remove(gone); err != nil {
		t.Fatal(err)
	}
	if err := CacheInUnchecked("cache"); err == nil || engine.cache != "" {
		t.Errorf("a cache in a directory that is gone is kept in %q", engine.cache)
	}
}

func TestACacheIsNotKeptWhereAFileStands(t *testing.T) {
	dir := t.TempDir()
	unstarted(t)
	if err := CacheInUnchecked(dir); err != nil {
		t.Fatal(err)
	}
	if err := os.Remove(engine.cache); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(engine.cache, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := CacheInUnchecked(dir); err == nil {
		t.Error("a cache is kept in a file")
	}
}

func TestADirectoryThatIsNotThereIsNotJudged(t *testing.T) {
	_, dir, _ := nested(t)
	for _, path := range []string{filepath.Join(dir, "none"), filepath.Join(dir, "none", "cache")} {
		if err := guarded(path); !errors.Is(err, fs.ErrNotExist) {
			t.Errorf("%s is judged: %v", path, err)
		}
	}
}

func TestAFileThatCannotBeReadHasNoDigest(t *testing.T) {
	place := t.TempDir()
	if digest, err := digestOf(place); err == nil {
		t.Errorf("a directory has the digest %s", digest)
	}
	if err := summed(filepath.Join(place, "none")); !errors.Is(err, fs.ErrNotExist) {
		t.Errorf("a directory that is not there is summed: %v", err)
	}
	// A link that leads nowhere is a file nobody can read.
	if err := os.Symlink(filepath.Join(place, "none"), filepath.Join(place, "code")); err != nil {
		t.Fatal(err)
	}
	for name, work := range map[string]func(string) error{"swept": swept, "summed": summed} {
		if err := work(place); !errors.Is(err, fs.ErrNotExist) {
			t.Errorf("a file that cannot be read is %s: %v", name, err)
		}
	}
}

func TestADigestThatCannotBeWrittenIsSaid(t *testing.T) {
	place := t.TempDir()
	code := filepath.Join(place, "code")
	if err := os.WriteFile(code, []byte("code"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(filepath.Join(place, "none", "digest"), code+sum); err != nil {
		t.Fatal(err)
	}
	if err := summed(place); !errors.Is(err, fs.ErrNotExist) {
		t.Errorf("a digest that cannot be written is written: %v", err)
	}
}

func TestACacheThatCannotBeOpenedIsNotReadThrough(t *testing.T) {
	path := again(t, t.TempDir())
	place := engine.cache
	// The directory the machine code is kept in, where a file stands.
	inside, err := filepath.Rel(place, path)
	if err != nil {
		t.Fatal(err)
	}
	kept := filepath.Join(place, strings.Split(inside, string(filepath.Separator))[0])
	if err := os.RemoveAll(kept); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(kept, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := summed(place); err != nil {
		t.Fatal(err)
	}
	if _, _, err := compileThrough(place, ""); err == nil {
		t.Error("an engine is read through a cache that is a file")
	}
}
