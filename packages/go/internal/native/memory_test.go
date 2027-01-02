package native

import (
	"bytes"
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

// around is what stands around a buffer that was handed out, and is to stand
// there after.
const around = 0xA5

// handed is a buffer of size bytes at at, within the sixteen words from from
// on, which hold [around] before it is written.
type handed struct {
	from, at, size uint32
}

// within holds lent, which is what numbers are lent as, to the buffer: each
// number in its place, a whole word in, and nothing written beside it.
func (h *handed) within(t *testing.T, f *Frame, lent Arg, numbers []uint32) error {
	start, count := uint32(lent[0]), uint32(lent[1])
	if count != 3 || start%word != 0 || start < h.at || start+count*word > h.at+h.size {
		t.Errorf("%d numbers are lent at %d, in the %d bytes at %d", count, start, h.size, h.at)
	}
	for place, number := range numbers {
		if read, _ := f.inst.memory.ReadUint32Le(start + uint32(place)*word); read != number {
			t.Errorf("the number %d is lent as %d", number, read)
		}
	}
	held, err := f.read(h.from, 16*word)
	for place, one := range held {
		outside := h.from+uint32(place) < h.at || h.from+uint32(place) >= h.at+h.size
		if outside && one != around {
			t.Errorf("the byte %d from a buffer of %d is written over", int64(h.from)+int64(place)-int64(h.at), h.size)
		}
	}
	return err
}

func TestNumbersAreLentWithinTheBufferHandedOutWhereverItStarts(t *testing.T) {
	numbers := []uint32{1, 1 << 31, 3}
	for past := range uint32(word) {
		var buffer handed
		_, err := scripting("lunarlight_buffer_new", "lunarlight_buffer_free",
			func(f *Frame, params []uint64) []uint64 {
				from := f.inst.scratch + page/2
				buffer = handed{from: from, at: from + 4*word + past, size: uint32(params[0])}
				f.inst.memory.Write(from, bytes.Repeat([]byte{around}, 16*word))
				f.inst.memory.WriteUint32Le(uint32(params[1]), buffer.at)
				f.inst.memory.WriteUint32Le(uint32(params[1])+word, buffer.size)
				return []uint64{uint64(Done)}
			},
			func(f *Frame) (struct{}, error) {
				lent := f.Numbers(numbers)
				err := buffer.within(t, f, lent, numbers)
				// The library never made the buffer, so it is not handed back.
				f.lent = nil
				return struct{}{}, errors.Join(err, f.err)
			})
		if err != nil {
			t.Error(err)
		}
	}
}

func TestASizeIsLentByItsAddressInThePageOfOutParameters(t *testing.T) {
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		at := uint32(f.Size(1 << 20)[0])
		read, _ := f.inst.memory.ReadUint32Le(at)
		if at != f.inst.scratch+slotNumber || read != 1<<20 {
			t.Errorf("a size is lent at %d of the page as %d", int64(at)-int64(f.inst.scratch), read)
		}
		return struct{}{}, nil
	})
	if err != nil {
		t.Fatal(err)
	}
}
