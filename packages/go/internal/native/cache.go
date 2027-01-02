package native

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"io"
	"io/fs"
	"os"
	"path/filepath"
)

// ErrStarted is a cache named after the engine was compiled without it.
var ErrStarted = errors.New("the engine has started, and its cache is named before it does")

// ErrNoDirectory is a cache named by an empty path, which would be the
// directory the process happens to run in.
var ErrNoDirectory = errors.New("a cache is kept in a directory, and none is named")

// ErrUnjudged is a cache on a system whose rights are not read here.
var ErrUnjudged = errors.New("who may write a directory cannot be read on this system, and what a cache holds is run")

// UnguardedError is a path of a cache that somebody else could write, or put
// something else in place of.
type UnguardedError struct {
	// Path is the path: the directory, one above it, or what stands in it.
	Path string
}

// Error says which path it is, and why it matters.
func (e *UnguardedError) Error() string {
	return e.Path + " is a link, or can be written by another user, and what a cache holds is run"
}

// sum is what the name of a file's digest ends in.
const sum = ".sha256"

// CacheIn has the engine's machine code kept in dir, which is made where it
// is missing. It refuses a directory that another user could write, and any
// where who may write one cannot be read.
func CacheIn(dir string) error { return cacheIn(dir, true) }

// CacheInUnchecked is CacheIn on the caller's word that nobody else may
// write dir.
func CacheInUnchecked(dir string) error { return cacheIn(dir, false) }

// cacheIn keeps the engine's machine code in dir, and judges who may write
// it where isJudged.
func cacheIn(dir string, isJudged bool) error {
	engine.mu.Lock()
	defer engine.mu.Unlock()
	if engine.runtime != nil || engine.unusable != nil {
		return ErrStarted
	}
	if err := refusal(dir, isJudged); err != nil {
		return err
	}
	held, err := filepath.Abs(dir)
	if err == nil {
		err = os.MkdirAll(held, 0o700)
	}
	if err == nil {
		held, err = filepath.EvalSymlinks(held)
	}
	if err != nil {
		return err
	}
	judged := ""
	if isJudged {
		if err := guarded(held); err != nil {
			return err
		}
		judged = held
	}
	// A directory of the engine's own, by its digest, so no file of another
	// is read or removed.
	digest := sha256.Sum256(binary)
	place := filepath.Join(held, "lunarlight-"+hex.EncodeToString(digest[:8]))
	if err := os.MkdirAll(place, 0o700); err != nil {
		return err
	}
	engine.cache, engine.judged = place, judged
	return nil
}

// above is each directory above dir, from the root down.
func above(dir string) []string {
	parent := filepath.Dir(dir)
	if parent == dir {
		return nil
	}
	return append(above(parent), parent)
}

// refusal is why a cache in dir is refused before anything is made there:
// it names no directory, or it is to be judged where nobody can judge one.
func refusal(dir string, isJudged bool) error {
	if dir == "" {
		return ErrNoDirectory
	}
	if isJudged {
		return unjudged
	}
	return nil
}

// guarded refuses dir, a path with no link in it, where another user could
// write it, anything in it, or a directory above it, since whoever can write
// that can put another in its place.
//
// It goes from the root down and follows no link, so that each directory is
// known to be nobody else's to replace before the next is asked about.
func guarded(dir string) error {
	for _, path := range above(dir) {
		info, err := os.Lstat(path)
		if err != nil {
			return err
		}
		if !info.IsDir() || !isGuarded(info, true) {
			return &UnguardedError{Path: path}
		}
	}
	// It follows no link either, and one that stands there is refused: what
	// it leads to is judged by nobody.
	return filepath.WalkDir(dir, func(path string, entry fs.DirEntry, err error) error {
		var info fs.FileInfo
		if err == nil {
			info, err = entry.Info()
		}
		if err != nil {
			return err
		}
		if !info.IsDir() && !info.Mode().IsRegular() || !isGuarded(info, false) {
			return &UnguardedError{Path: path}
		}
		return nil
	})
}

// files is every file under place but the digests.
func files(place string) ([]string, error) {
	var found []string
	err := filepath.WalkDir(place, func(path string, entry fs.DirEntry, err error) error {
		if err == nil && !entry.IsDir() && filepath.Ext(path) != sum {
			found = append(found, path)
		}
		return err
	})
	return found, err
}

// digestOf is the digest of the file at path, in hexadecimal.
func digestOf(path string) ([]byte, error) {
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer func() { _ = file.Close() }()
	hash := sha256.New()
	if _, err := io.Copy(hash, file); err != nil {
		return nil, err
	}
	return hex.AppendEncode(nil, hash.Sum(nil)), nil
}

// swept removes each file under place that is not what its digest says, or
// has none. wazero checks a part of a file alone, runs what the rest says,
// and leaves one it refuses where it is, to be refused at every start. The
// digest finds what a disk damaged, and nothing of whoever may write there:
// wazero opens the file anew by its path, and takes no bytes it is handed.
func swept(place string) error {
	found, err := files(place)
	if err != nil {
		return err
	}
	var failed error
	for _, path := range found {
		digest, err := digestOf(path)
		if err != nil {
			return err
		}
		if kept, err := os.ReadFile(path + sum); err == nil && bytes.Equal(kept, digest) {
			continue
		}
		failed = errors.Join(failed, os.Remove(path), os.RemoveAll(path+sum))
	}
	return failed
}

// summed writes the digest of each file under place that has none.
func summed(place string) error {
	found, err := files(place)
	if err != nil {
		return err
	}
	for _, path := range found {
		if _, err := os.Stat(path + sum); err == nil {
			continue
		}
		digest, err := digestOf(path)
		if err != nil {
			return err
		}
		if err := os.WriteFile(path+sum, digest, 0o600); err != nil {
			return err
		}
	}
	return nil
}
