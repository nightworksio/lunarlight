package native_test

import (
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// TestEveryFunctionNamedIsOneTheHeaderDeclares holds each name of the
// library's functions the module's packages call to bindings/c/lunarlight.h:
// the engine is called by name, so a name it lacks is a fault found only by
// the call that makes it.
func TestEveryFunctionNamedIsOneTheHeaderDeclares(t *testing.T) {
	root := vectors.Root(t)
	header, err := os.ReadFile(filepath.Join(root, "bindings", "c", "lunarlight.h"))
	if err != nil {
		t.Fatal(err)
	}
	declared := map[string]bool{}
	for _, found := range regexp.MustCompile(`\b(lunarlight_[a-z0-9_]+)\(`).FindAllSubmatch(header, -1) {
		declared[string(found[1])] = true
	}
	named := regexp.MustCompile(`"(lunarlight_[a-z0-9_]+)"`)
	module := filepath.Join(root, "packages", "go")
	read := 0
	err = filepath.WalkDir(module, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() || !strings.HasSuffix(path, ".go") || strings.HasSuffix(path, "_test.go") {
			return err
		}
		source, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		for _, found := range named.FindAllSubmatch(source, -1) {
			read++
			if name := string(found[1]); !declared[name] {
				t.Errorf("%s calls %s, which lunarlight.h does not declare", path, name)
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	if read == 0 {
		t.Fatal("no package of the module names a function of the library")
	}
}
