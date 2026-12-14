# lunarlight-statement

Reading a bank's export in Python, MT940, CAMT.053, CODA, a bank's CSV or
PayPal's, with the engine of the Rust crate `lunarlight-statement`, reached
through `lunarlight-native`.

```python
from lunarlight.statement import Options, detect, read

data = open("export.sta", "rb").read()
detect(data)                       # 'mt940'
found = read(data, Options(year=2026))
for statement, check in zip(found.statements, found.checks):
    print(statement["account"], check)
```

`detect` tells the format of a file from its bytes without reading all of
it, and `formats()` names every format in the order it tries them. `read`
reads every statement of a file as the format `Options` names, or as the
one it is detected to be, with the check of each: `"balanced"`,
`{"unchecked": why}`, or `{"unbalanced": {"difference": …}}` where the
opening balance and the entries do not add up to the closing balance. A
statement that does not add up is read all the same. Each statement is the
JSON the engine writes, read into dicts and lists.

`Options(year, limits=None, format=None)` holds the year a file is read in,
which settles a two-digit year, since a component reads no clock, and the
limits on its size, lines and fields that are lowered or raised. Options
are checked when they are made, and a year, a limit or a format the engine
does not take raises `ValueError` in the crate's words. A file that cannot
be read raises `Unreadable`, whose `kind` every language shares and whose
message names a line or a limit, never content of the file.

Every answer is the engine's, the answer of the Rust crate, the PHP
extension and the TypeScript package to the cases of `vectors/statement/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
