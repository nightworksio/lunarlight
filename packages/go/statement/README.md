# statement

Reading a bank's export in Go, MT940, CAMT.053, CODA, a bank's CSV or
PayPal's, with the engine of the Rust crate `lunarlight-statement`,
embedded in the module `github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/statement"

data, _ := os.ReadFile("export.sta")
format, found, err := statement.Detect(data) // "mt940", true
options, err := statement.NewOptions(2026, nil, "")
read, err := statement.Read(data, options)
for at, one := range read.Statements {
	fmt.Println(one["account"], read.Checks[at])
}
```

`Detect` tells the format of a file from its bytes without reading all of
it, and `Formats()` names every format in the order it tries them.

`Read` reads every statement of a file as the format `Options` names, or
as the one it is detected to be, with the check of each: `"balanced"`,
`{"unchecked": why}`, or `{"unbalanced": {"difference": …}}` where the
opening balance and the entries do not add up to the closing balance. A
statement that does not add up is read all the same.

Each statement is the JSON the engine writes, read into maps and slices,
each number a `json.Number`.

`NewOptions(year, limits, format)` holds the year a file is read in, which
settles a two-digit year, since a component reads no clock, the limits on
its size, lines and fields that are lowered or raised, and the format it is
read as; `OptionsFromJSON` reads them as a configuration writes them.

Options are checked when they are made, and a year, a limit or a format the
engine does not take is an error of kind `request` in the crate's words. A
file that cannot be read is an `*UnreadableError`, whose `Kind` every
language shares and whose message names a line or a limit, never content of
the file.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/statement/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
