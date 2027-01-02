# @nightworksio/lunarlight-csv

CSV read from the bytes a person or a tool exports, and written so that a
spreadsheet opens it as text.

A file comes from a spreadsheet, a bank or a script, each in its own dialect:
a comma, a semicolon where the comma is the decimal sign, a tab from "Unicode
text", a byte order mark, UTF-16, or Windows-1252 from an old export. A file
written for a person is opened in a spreadsheet, which runs a cell that starts
like a formula.

It answers as the Rust crate `lunarlight-csv` does, and the shared vectors in
`vectors/csv` hold both to that, in Node and inside workerd.

```ts
import { Limits, Reading, Writer, unguarded } from '@nightworksio/lunarlight-csv';

const table = new Reading().read(new TextEncoder().encode('﻿naam;bedrag\r\nCafé;-5\r\n'));
table.delimiter(); // ';', the one that cuts the first row the most
table.rows()[1]?.cells(); // ['Café', '-5']

new Reading().limits(new Limits().rows(10)).windows1252().read(exported);

new Writer().row(['name', '=1+1', 'a;b']); // "name,'=1+1,\"a;b\"\r\n"
unguarded("'=1+1"); // '=1+1'
```

- `Reading.read` takes bytes, read through `lines`' `Decoding`: UTF-8
  without its byte order mark, UTF-16 in the byte order its mark says,
  and with `windows1252()` bytes that are not UTF-8 as Windows-1252, as
  WHATWG's encoding standard reads it.
  `Reading.text` takes text read already, its mark left out too; half of a
  surrogate pair in it is refused as `not_text`. `Reading.decode` gives the
  text of bytes alone, before it is cut.
- A cell may be quoted, and then holds the delimiter, a line end or a
  doubled quote; a quote opens a cell only at its very start. A row ends at
  `\n`, with the `\r` before it.
- The delimiter is the one named, or the one of `,`, `;`, tab and `|` under
  which the first row has the most cells, the first of them on a tie and `,`
  where none cuts it.
- `Limits` bound the file's bytes, counted before they are decoded, its rows,
  one row, the cells of a row and of the file, and one cell, each in bytes of
  UTF-8 as in Rust. A file past one, a quote that never closes and a byte
  that is not text are a `CsvError`, a `lines` `Refusal` as every reader's
  is, whose `kind` is `too_large`, `too_many_rows`, `row_too_long`,
  `too_many_cells`, `too_many_file_cells`, `cell_too_long`, `unclosed` or
  `not_text`. Its `at` is the byte of the file, and `line` the line that byte
  is on: where a row starts, the first row past the rows read, the byte that
  is not text, or the limit of a file too large.
- `Writer` quotes a cell that holds a quote, a line end or any of the four
  delimiters, so it reads back whole whichever a reader finds, and ends a row
  with `\r\n`. `MARK` is the byte order mark that makes Excel read UTF-8.
- `guarded` puts a `'` before a cell a spreadsheet would run: one that starts
  with a tab or a carriage return, or whose first sign after spaces, tabs and
  line ends is `=`, `+`, `-`, `@` or a full-width form of one, as OWASP
  advises. A plain decimal number, an optional sign, digits, and optionally
  one `.` or `,` and digits, is a number to a spreadsheet and runs nothing, so
  `-5`, `+5.5` and `-12,50` are written as they are; `-5e3`, `- 5`, `-5+1`
  and `-1,000.50` are guarded. A
  cell of `'`s before such a cell is guarded too, so `unguarded` takes the
  guard off exactly where it was put on.
- A `Table` and a `Row` keep their cells in private fields, so neither shows
  one when it is inspected, and a `CsvError` holds nothing of the file.
