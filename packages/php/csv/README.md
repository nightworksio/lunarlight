# nightworksio/lunarlight-csv

CSV read from the bytes a person or a tool exports, and written so that a
spreadsheet opens it as text. A file comes from a spreadsheet, a bank or a
script, each in its own dialect: a comma, a semicolon where the comma is the
decimal sign, a tab from "Unicode text", a byte order mark, UTF-16, or
Windows-1252 from an old export. A file written for a person is opened in a
spreadsheet, which runs a cell that starts like a formula. It answers as the
Rust crate `lunarlight-csv` does, and the shared vectors in `vectors/csv`
hold both to that. PHP 8.4, and nothing else.

```php
use Lunarlight\Csv\Guard;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Writer;

$table = new Reading()->read("\xEF\xBB\xBFnaam;bedrag\r\nCafé;-5\r\n");
$table->delimiter();                 // ';', the one that cuts the first row the most
$table->rows()[1]->cells();          // ['Café', '-5']
$table->rows()[1]->line;             // 2

new Reading()->limits(new Limits()->rows(10))->windows1252()->read($export);

new Writer()->row(['name', '=1+1', 'a;b']);   // "name,'=1+1,\"a;b\"\r\n"
Guard::unguarded("'=1+1");                    // '=1+1'
```

- `Reading::read` takes bytes: UTF-8 without its byte order mark, UTF-16 in
  the byte order its mark says, and with `windows1252()` bytes that are not
  UTF-8 as Windows-1252, as WHATWG's encoding standard reads it.
  `Reading::text` takes UTF-8 read already, its mark left out too, and
  `Reading::decode` gives the text of bytes alone, before it is cut.
- A cell may be quoted, and then holds the delimiter, a line end or a
  doubled quote; a quote opens a cell only at its very start. A row ends at
  `\n`, with the `\r` before it.
- The delimiter is the one named, or the one of `,`, `;`, tab and `|` under
  which the first row has the most cells, the first of them on a tie and `,`
  where none cuts it.
- `Limits` bound the file's bytes, counted before they are decoded, its rows,
  one row and one cell. A file past one, a quote that never closes and a byte
  that is not text are a `CsvError` whose `kind()` is `too_large`,
  `too_many_rows`, `row_too_long`, `cell_too_long`, `unclosed` or `not_text`,
  with the `line()` of its row and, for a byte, its place `at()`.
- `Writer` quotes a cell that holds a quote, a line end or any of the four
  delimiters, so it reads back whole whichever a reader finds, and ends a row
  with `\r\n`. `Writer::MARK` is the byte order mark that makes Excel read
  UTF-8.
- `Guard::guarded` puts a `'` before a cell a spreadsheet would run: one that
  starts with a tab or a carriage return, or whose first sign after spaces,
  tabs and line ends is `=`, `+`, `-`, `@` or a full-width form of one, as
  OWASP advises. A plain decimal number, an optional sign, digits, and
  optionally a `.` and digits, is a number to a spreadsheet and runs
  nothing, so `-5` and `+5.5` are written as they are; `-5e3`, `- 5` and
  `-5+1` are guarded. A cell of `'`s before such a cell is guarded too, so
  `Guard::unguarded` takes the guard off exactly where it was put on.
- Neither a `Table` nor a `Row` shows a cell when it is dumped, and a
  `CsvError` holds nothing of the file.
