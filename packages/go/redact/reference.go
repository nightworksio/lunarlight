package redact

import (
	"context"

	"github.com/nightworksio/lunarlight-go/internal/native"
)

// ReferenceMostBytes is the longest name of a secret, in bytes, that
// [IsReference] holds to be one: as long as the longest name a marker
// shows, so that every one can be written as [REDACTED:NAME].
const ReferenceMostBytes = 64

// ReferenceMostWordBytes is the longest word, in bytes, of a name that
// [IsReference] holds to be one. A Base32 secret of 80 bits is 16
// capitals, so no such secret is one word of a name.
const ReferenceMostWordBytes = 15

// IsReference answers whether name is plainly the name of a secret and no
// secret, one a redactor leaves as a reference: words of capitals, each
// with digits after it or none, or of digits alone, joined by _, beginning
// with a capital, such as SERVER_TOKEN. A program that keeps secrets by
// name holds its names to this, so that none is a value a redactor would
// take. A name that is not UTF-8 is none.
func IsReference(ctx context.Context, name string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_redact_is_reference", f.Text(name), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
	return is, raised(err)
}
