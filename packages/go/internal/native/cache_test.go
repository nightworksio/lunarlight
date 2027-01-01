package native

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
)

// unstarted has the test start an engine of its own, and gives back the one
// that ran before it.
func unstarted(t *testing.T) {
	t.Helper()
	engine.mu.Lock()
	defer engine.mu.Unlock()
	cache, judged, made, compiled := engine.cache, engine.judged, engine.runtime, engine.compiled
	unusable, current, carried := engine.unusable, engine.current, engine.carried
	forget := func() {
		engine.cache, engine.judged, engine.runtime, engine.compiled = "", "", nil, nil
		engine.unusable, engine.current, engine.carried = nil, nil, nil
	}
	forget()
	t.Cleanup(func() {
		engine.mu.Lock()
		defer engine.mu.Unlock()
		engine.cache, engine.judged, engine.runtime, engine.compiled = cache, judged, made, compiled
		engine.unusable, engine.current, engine.carried = unusable, current, carried
	})
}

// named names dir for the cache, by the call that takes one on this system.
func named(dir string) error {
	if unjudged == nil {
		return CacheIn(dir)
	}
	return CacheInUnchecked(dir)
}

// again starts another engine out of dir, and answers the file of machine
// code that stands there after it.
func again(t *testing.T, dir string) string {
	t.Helper()
	unstarted(t)
	if err := named(dir); err != nil {
		t.Fatalf("the cache is refused: %v", err)
	}
	if err := Start(); err != nil {
		t.Fatalf("the engine does not start: %v", err)
	}
	if carried, err := Carries("redact"); err != nil || !carried {
		t.Fatalf("the engine does not answer: %v", err)
	}
	kept, err := files(engine.cache)
	if err != nil || len(kept) != 1 {
		t.Fatalf("the cache holds %v: %v", kept, err)
	}
	return kept[0]
}

func TestTheEngineIsReadOutOfItsCache(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "made", "for it")
	path := again(t, dir)
	first, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	second, err := os.Stat(again(t, dir))
	if err != nil {
		t.Fatal(err)
	}
	if !os.SameFile(first, second) || !first.ModTime().Equal(second.ModTime()) {
		t.Fatal("the second start compiled the engine again")
	}
}

func TestADamagedFileIsCompiledAgain(t *testing.T) {
	dir := t.TempDir()
	path := again(t, dir)
	whole, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	// The first function's place in the code, which wazero reads unchecked,
	// after its header, its version and the count of the functions.
	place := 7 + int(whole[6]) + 4
	for name, damage := range map[string]func([]byte) []byte{
		"no byte":              func([]byte) []byte { return nil },
		"half of it":           func(held []byte) []byte { return held[:len(held)/2] },
		"a function elsewhere": func(held []byte) []byte { held[place] ^= 1; return held },
	} {
		if err := os.WriteFile(path, damage(append([]byte(nil), whole...)), 0o600); err != nil {
			t.Fatal(err)
		}
		damaged, err := digestOf(path)
		if err != nil {
			t.Fatal(err)
		}
		mended, err := digestOf(again(t, dir))
		if err != nil {
			t.Fatal(err)
		}
		if string(mended) == string(damaged) {
			t.Errorf("a file with %s is left where it is", name)
		}
	}
	if err := os.Remove(path + sum); err != nil {
		t.Fatal(err)
	}
	again(t, dir)
	if _, err := os.Stat(path + sum); err != nil {
		t.Errorf("a file without its digest is given none: %v", err)
	}
}

func TestAnEngineWhoseCacheIsGoneIsCompiledWithoutIt(t *testing.T) {
	unstarted(t)
	dir := t.TempDir()
	if err := named(dir); err != nil {
		t.Fatal(err)
	}
	if err := os.RemoveAll(engine.cache); err != nil {
		t.Fatal(err)
	}
	if err := Start(); err != nil {
		t.Fatalf("the engine does not start: %v", err)
	}
	if left, err := os.ReadDir(dir); err != nil || len(left) != 0 {
		t.Fatalf("the engine was not compiled without its cache: %v, %v", left, err)
	}
}

func TestACacheIsNamedByADirectoryBeforeTheEngineStarts(t *testing.T) {
	if err := Start(); err != nil {
		t.Fatal(err)
	}
	if err := CacheIn(t.TempDir()); !errors.Is(err, ErrStarted) {
		t.Errorf("a cache named too late answers %v", err)
	}
	unstarted(t)
	if err := CacheIn(""); !errors.Is(err, ErrNoDirectory) {
		t.Errorf("a cache without a directory answers %v", err)
	}
	file := filepath.Join(t.TempDir(), "file")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := named(file); err == nil {
		t.Error("a cache in a file is taken")
	}
	if engine.cache != "" {
		t.Errorf("a refused cache is kept: %s", engine.cache)
	}
}

func TestADirectoryThatCannotBeJudgedIsTakenOnTheCallersWordAlone(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "cache")
	unstarted(t)
	if unjudged != nil {
		if err := CacheIn(dir); !errors.Is(err, ErrUnjudged) || engine.cache != "" {
			t.Errorf("a directory nobody can judge answers %v", err)
		}
		if _, err := os.Stat(dir); !errors.Is(err, os.ErrNotExist) {
			t.Errorf("a directory is made though it is refused: %v", err)
		}
	}
	if err := os.Mkdir(dir, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(dir, 0o777); err != nil {
		t.Fatal(err)
	}
	if err := CacheInUnchecked(dir); err != nil {
		t.Fatalf("a directory the caller vouches for is refused: %v", err)
	}
	if err := Start(); err != nil {
		t.Fatal(err)
	}
	if kept, err := files(engine.cache); err != nil || len(kept) != 1 {
		t.Fatalf("the cache holds %v: %v", kept, err)
	}
}

// nested is dir with a directory above it and one in it, all the user's own,
// by the path a refusal names.
func nested(t *testing.T) (over, dir, held string) {
	t.Helper()
	if unjudged != nil {
		t.Skip("who may write a directory cannot be read here")
	}
	root, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	over = filepath.Join(root, "over")
	dir = filepath.Join(over, "cache")
	held = filepath.Join(dir, "held")
	if err := os.MkdirAll(held, 0o700); err != nil {
		t.Fatal(err)
	}
	return over, dir, held
}

func TestADirectoryChangedAfterItWasNamedIsNotRead(t *testing.T) {
	for name, change := range map[string]func(over string) error{
		"another behind a link": func(over string) error {
			if err := os.Rename(over, over+"-moved"); err != nil {
				return err
			}
			return os.Symlink(over+"-moved", over)
		},
		"one others can write": func(over string) error { return os.Chmod(over, 0o777) },
	} {
		t.Run(name, func(t *testing.T) {
			over, dir, _ := nested(t)
			unstarted(t)
			if err := CacheIn(dir); err != nil {
				t.Fatal(err)
			}
			if err := change(over); err != nil {
				t.Fatal(err)
			}
			if err := Start(); err != nil {
				t.Fatalf("the engine does not start: %v", err)
			}
			if kept, err := files(engine.cache); err != nil || len(kept) != 0 {
				t.Errorf("the engine wrote %v: %v", kept, err)
			}
		})
	}
}

func TestADirectoryAnotherUserCanWriteIsRefused(t *testing.T) {
	over, dir, held := nested(t)
	unstarted(t)
	link := filepath.Join(filepath.Dir(over), "link")
	if err := os.Symlink(dir, link); err != nil {
		t.Fatal(err)
	}
	for _, one := range []struct {
		path string
		mode os.FileMode
	}{
		{over, 0o777},
		{over, 0o720},
		{dir, 0o702},
		{dir, 0o777 | os.ModeSticky},
		{held, 0o770},
	} {
		if err := os.Chmod(one.path, one.mode); err != nil {
			t.Fatal(err)
		}
		for _, path := range []string{dir, link} {
			var refused *UnguardedError
			if err := CacheIn(path); !errors.As(err, &refused) || refused.Path != one.path {
				t.Errorf("%s at %v answers %v", one.path, one.mode, err)
			}
		}
		if err := os.Chmod(one.path, 0o700); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Chmod(over, 0o777|os.ModeSticky); err != nil {
		t.Fatal(err)
	}
	inside := filepath.Join(dir, "inside")
	if err := os.Symlink(held, inside); err != nil {
		t.Fatal(err)
	}
	var refused *UnguardedError
	if err := CacheIn(dir); !errors.As(err, &refused) || refused.Path != inside {
		t.Errorf("a link in the directory answers %v", err)
	}
	if err := os.Remove(inside); err != nil {
		t.Fatal(err)
	}
	if err := CacheIn(link); err != nil {
		t.Errorf("a directory of one's own under a sticky one is refused: %v", err)
	}
}
