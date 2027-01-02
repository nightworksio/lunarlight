package hls_test

import (
	"context"
	"errors"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/hls"
	"github.com/nightworksio/lunarlight-go/secret"
)

const playlist = "#EXTM3U\n#EXTINF:6,\nseg.ts\n"

const token = "hunter2-not-a-real-token"

func TestAnAddressInPiecesIsResolvedWithItsSecret(t *testing.T) {
	signed := secret.TextOf(secret.Plain("https://a.example/show/main.m3u8?t="), secret.Of(secret.New(token)))
	read, err := hls.Read(context.Background(), []byte(playlist), hls.Options{Address: &signed})
	if err != nil || read.Addresses[0]["resolved"] != "https://a.example/show/seg.ts" {
		t.Fatalf("a playlist fetched from a signed address is read as %v: %v", read, err)
	}
}

func TestAnAddressIsReplacedPlainOrInPieces(t *testing.T) {
	kept, err := hls.Rewrite(context.Background(), []byte(playlist), hls.Options{}, []*secret.Text{nil})
	if err != nil || kept != playlist {
		t.Fatalf("a playlist kept is written %q: %v", kept, err)
	}
	signed := secret.TextOf(secret.Plain("app://seg?t="), secret.Of(secret.New(token)))
	replaced, err := hls.Rewrite(context.Background(), []byte(playlist), hls.Options{}, []*secret.Text{&signed})
	if err != nil || !strings.Contains(replaced, "app://seg?t="+token) {
		t.Fatalf("a playlist rewritten is %q: %v", replaced, err)
	}
}

func TestEveryAddressOfWhatIsNoPlaylistIsReplaced(t *testing.T) {
	text := []byte("#EXT-X-NEW:uri=\"new\"\nseg.ts\n")
	found, err := hls.Every(context.Background(), text, hls.Options{})
	if err != nil || len(found) != 2 || found[0]["reference"] != "new" {
		t.Fatalf("every address is %v: %v", found, err)
	}
	signed := secret.TextOf(secret.Plain("app://new?t="), secret.Of(secret.New(token)))
	replaced, err := hls.RewriteEvery(context.Background(), text, hls.Options{}, []*secret.Text{&signed, nil})
	if err != nil || replaced != "#EXT-X-NEW:uri=\"app://new?t="+token+"\"\nseg.ts\n" {
		t.Fatalf("a text rewritten is %q: %v", replaced, err)
	}
	var refused *hls.Error
	if _, err := hls.Every(context.Background(), []byte{0xff}, hls.Options{}); !errors.As(err, &refused) || refused.Kind() != "encoding" {
		t.Fatalf("what is no text is refused with %v", err)
	}
}

func TestWhatIsWrittenWrongIsRefused(t *testing.T) {
	_, err := hls.Read(context.Background(), []byte("hush"), hls.Options{})
	var refused *hls.Error
	if !errors.As(err, &refused) || refused.Kind() != "not_a_playlist" || refused.Error() == "" || refused.Unwrap() == nil {
		t.Fatalf("what is no playlist is refused with %v", err)
	}
	t.Logf("what is no playlist is refused at line %d, byte %d", refused.Line(), refused.At())
	if _, err := hls.Rewrite(context.Background(), []byte(playlist), hls.Options{}, nil); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a rewrite that replaces too few addresses is refused with %v", err)
	}
	if _, err := hls.Read(context.Background(), []byte(playlist), hls.Options{Imported: [][2]string{{"a", "1"}, {"a", "2"}}}); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a variable imported twice is refused with %v", err)
	}
}

func TestWhatIsNoValueIsNone(t *testing.T) {
	if _, ok, err := hls.Value(context.Background(), "a b"); ok || err != nil {
		t.Fatalf("what is no value is read as one: %v", err)
	}
	if value, ok, err := hls.Value(context.Background(), "416x234"); !ok || err != nil || value["resolution"] == nil {
		t.Fatalf("a resolution is read as %v: %v", value, err)
	}
}
