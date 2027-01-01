package native

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// lending is what lending b in an operation of secret comes to.
func lending(b []byte) error {
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		f.Bytes(b)
		return struct{}{}, f.err
	})
	return err
}

func TestAnInputPastTheMemorysCeilingIsAFault(t *testing.T) {
	engine.mu.Lock()
	made, err := started()
	var size uint32
	if err == nil {
		size = made.memory.Size()
	}
	engine.mu.Unlock()
	if err != nil {
		t.Fatalf("the engine cannot be started: %v", err)
	}
	unstarted(t)
	ceiling := memoryPages
	t.Cleanup(func() { memoryPages = ceiling })
	// A ceiling a little above what the engine starts with, so a test need
	// not hand it hundreds of megabytes.
	memoryPages = size/page + 16
	// Sixteen pages are a mebibyte.
	said := fmt.Sprintf("does not fit the engine's memory, of at most %d MiB", memoryPages/16)
	// The engine has no room left for the first, and never has for the second.
	for _, pages := range []uint32{32, memoryPages + 1} {
		err = lending(make([]byte, pages*page))
		if !errors.Is(err, lunarlight.ErrFault) || !strings.Contains(err.Error(), said) {
			t.Fatalf("an input of %d pages, past the ceiling, answers %v", pages, err)
		}
	}
	if err := lending([]byte("small")); err != nil {
		t.Fatalf("the engine does not answer after an input past its ceiling: %v", err)
	}
}

func TestTheCeilingIsMemoryPages(t *testing.T) {
	// The ceiling README.md names.
	if memoryPages != MemoryPages || MemoryPages*page != 384<<20 {
		t.Fatalf("the ceiling is %d pages", memoryPages)
	}
}
