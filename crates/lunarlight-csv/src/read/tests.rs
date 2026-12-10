use super::*;

fn cells(text: &str) -> Vec<Vec<String>> {
    let table = Reading::new()
        .delimiter(Delimiter::Comma)
        .text(text)
        .unwrap();
    table.into_rows().into_iter().map(Row::into_cells).collect()
}

fn refusal(text: &str, limits: Limits) -> Error {
    Reading::new()
        .delimiter(Delimiter::Comma)
        .limits(limits)
        .text(text)
        .unwrap_err()
}

#[test]
fn a_file_is_rows_of_cells_numbered_by_the_line_they_start_on() {
    let table = Reading::new().text("a,b\n\nc,\"d\ne\"\nf").unwrap();
    let lines: Vec<usize> = table.rows().iter().map(Row::line).collect();
    assert_eq!(lines, [1, 2, 3, 5]);
    assert_eq!(
        cells("a,b\n\nc,\"d\ne\"\nf"),
        [vec!["a", "b"], vec![""], vec!["c", "d\ne"], vec!["f"]]
    );
}

#[test]
fn the_last_row_needs_no_line_break_and_a_final_break_adds_no_row() {
    assert_eq!(cells("a,b"), [["a", "b"]]);
    assert_eq!(cells("a,b\n"), [["a", "b"]]);
    assert_eq!(cells("a,b\r\nc,d\r\n"), [["a", "b"], ["c", "d"]]);
    assert_eq!(cells("a,"), [["a", ""]]);
    assert_eq!(cells(","), [["", ""]]);
    assert_eq!(cells("\"\""), [[""]]);
    assert_eq!(cells(""), Vec::<Vec<String>>::new());
    assert_eq!(cells("a\rb"), [["a\rb"]]);
}

#[test]
fn a_quoted_cell_holds_delimiters_line_breaks_and_doubled_quotes() {
    assert_eq!(
        cells("\"a,b\",\"say \"\"hi\"\"\",\"\",\"x\r\ny\""),
        [["a,b", "say \"hi\"", "", "x\r\ny"]]
    );
    assert_eq!(cells("\"a\"\r\n\"b\""), [["a"], ["b"]]);
}

#[test]
fn a_quote_inside_a_cell_is_text() {
    assert_eq!(cells("5\" pijp,a\"b\"c"), [["5\" pijp", "a\"b\"c"]]);
    assert_eq!(cells("\"a\"b,c"), [["ab", "c"]]);
    assert_eq!(cells("\"a\"\"\"b\""), [["a\"b\""]]);
}

#[test]
fn another_delimiter_cuts_the_same_way() {
    let table = Reading::new()
        .delimiter(Delimiter::Semicolon)
        .text("a;b,c;\"d;e\"")
        .unwrap();
    assert_eq!(table.rows()[0].cells(), ["a", "b,c", "d;e"]);
    assert_eq!(table.delimiter(), Delimiter::Semicolon);
}

#[test]
fn a_row_says_whether_it_holds_anything_and_gives_no_cell_past_its_end() {
    let table = Reading::new().text(" , \nx,y").unwrap();
    assert!(table.rows()[0].is_blank());
    assert!(!table.rows()[1].is_blank());
    let row = &table.rows()[1];
    assert_eq!((row.cell(0), row.cell(1), row.cell(2)), ("x", "y", ""));
}

#[test]
fn the_delimiter_is_the_one_that_cuts_the_first_row_into_the_most_cells() {
    let found = |text: &str| Reading::new().text(text).unwrap().delimiter().char();
    assert_eq!(found("a;b;c\n1,5;2;3"), ';');
    assert_eq!(found("a\tb\tc,d"), '\t');
    assert_eq!(found("a|b|c;d"), '|');
    assert_eq!(found("a,b,c"), ',');
    // Of two that cut it alike, the first of `,`, `;`, tab and `|`.
    assert_eq!(found("a;b,c"), ',');
    assert_eq!(found("a|b\tc"), '\t');
    // Where none cuts it, the comma, whatever later rows hold.
    assert_eq!(found("name\na;b"), ',');
    assert_eq!(found(""), ',');
    // A delimiter inside quotes cuts nothing.
    assert_eq!(found("\"a;b;c\",d"), ',');
    // A first row a delimiter cannot cut within the row's limit counts for
    // none.
    let short = Reading::new().limits(Limits::new().row_bytes(4));
    assert_eq!(
        short.text("a;b\n").map(|table| table.delimiter()),
        Ok(Delimiter::Semicolon)
    );
    assert_eq!(
        short.text("a;b;c;d\n").map(|table| table.delimiter()),
        Err(Error::on(Kind::RowTooLong { most: 4 }, 1))
    );
    let unclosed = Reading::new().text("\"a;b");
    assert_eq!(unclosed, Err(Error::on(Kind::Unclosed, 1)));
}

#[test]
fn bytes_are_read_as_utf8_or_utf16_after_their_mark() {
    let read = |bytes: &[u8]| Reading::new().read(bytes).unwrap();
    let plain = read(b"a,b\n");
    assert_eq!((plain.encoding(), plain.marked()), (Encoding::Utf8, false));
    let marked = read(b"\xEF\xBB\xBFa;b\n");
    assert_eq!((marked.encoding(), marked.marked()), (Encoding::Utf8, true));
    assert_eq!(marked.rows()[0].cells(), ["a", "b"]);
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain("a\té\r\nb\tc".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let wide = read(&utf16);
    assert_eq!(
        (wide.encoding(), wide.marked(), wide.delimiter()),
        (Encoding::Utf16Le, true, Delimiter::Tab)
    );
    assert_eq!(wide.rows()[1].cells(), ["b", "c"]);
}

#[test]
fn the_text_of_bytes_is_what_a_reading_reads_them_as() {
    let utf16 = b"\xFE\xFF\x00a\x00\n\x00b";
    assert_eq!(Reading::new().decode(utf16).as_deref(), Ok("a\nb"));
    assert!(matches!(
        Reading::new().decode(b"\xEF\xBB\xBFab"),
        Ok(Cow::Borrowed("ab"))
    ));
    assert_eq!(
        Reading::new().windows_1252().decode(b"\xE9").as_deref(),
        Ok("é")
    );
    let refused = Reading::new().decode(b"a\n\xE9").unwrap_err();
    assert_eq!(
        (refused.kind(), refused.line(), refused.at()),
        ("not_text", Some(2), Some(2))
    );
    let large = Reading::new().limits(Limits::new().bytes(1)).decode(b"ab");
    assert_eq!(large, Err(Error::whole(Kind::TooLarge { most: 1 })));
}

#[test]
fn bytes_that_are_not_text_are_refused_where_they_are_unless_windows_1252_is_read() {
    let refused = Reading::new().read(b"a,b\nCaf\xE9").unwrap_err();
    assert_eq!(
        (refused.kind(), refused.line(), refused.at()),
        ("not_text", Some(2), Some(7))
    );
    let lone = Reading::new()
        .read(b"\xFF\xFEa\x00\n\x00\x00\xD8")
        .unwrap_err();
    assert_eq!(
        (lone.kind(), lone.line(), lone.at()),
        ("not_text", Some(2), Some(6))
    );
    let old = Reading::new()
        .windows_1252()
        .read(b"a,b\nCaf\xE9,\x80")
        .unwrap();
    assert_eq!(old.encoding(), Encoding::Windows1252);
    assert_eq!(old.rows()[1].cells(), ["Café", "€"]);
}

#[test]
fn the_bound_on_the_file_counts_its_bytes_before_they_are_decoded() {
    let reading = Reading::new().windows_1252().limits(Limits::new().bytes(2));
    assert_eq!(
        reading.read(b"\x80\x80").map(|table| table.rows().len()),
        Ok(1)
    );
    assert_eq!(
        reading.read(b"\x80\x80\x80"),
        Err(Error::whole(Kind::TooLarge { most: 2 }))
    );
    // A text is held to it by its own bytes.
    assert_eq!(reading.text("ab").map(|table| table.rows().len()), Ok(1));
    assert_eq!(
        reading.text("€"),
        Err(Error::whole(Kind::TooLarge { most: 2 }))
    );
    // A mark on text already read is left out too.
    let marked = Reading::new().text("\u{FEFF}a").unwrap();
    assert_eq!(
        (marked.marked(), marked.rows()[0].cells()),
        (true, &["a".to_owned()][..])
    );
}

#[test]
fn a_quote_that_never_closes_is_unclosed_on_the_line_its_row_starts() {
    assert_eq!(
        refusal("a\nb,\"c\nd\n", Limits::new()),
        Error::on(Kind::Unclosed, 2)
    );
}

#[test]
fn the_limits_are_held() {
    let rows = |text: &str, limits: Limits| {
        Reading::new()
            .delimiter(Delimiter::Comma)
            .limits(limits)
            .text(text)
            .map(|table| table.rows().len())
    };
    let two = Limits::new().rows(2);
    assert_eq!(rows("a\nb\n", two), Ok(2));
    assert_eq!(rows("a\nb", two), Ok(2));
    let many = Error::whole(Kind::TooManyRows { most: 2 });
    assert_eq!(refusal("a\nb\nc\n", two), many);
    assert_eq!(refusal("a\nb\nc", two), many);
    let line = Limits::new().row_bytes(4);
    assert_eq!(rows("abc\nab,c", line), Ok(2));
    let long = Error::on(Kind::RowTooLong { most: 4 }, 2);
    assert_eq!(refusal("abc\nab,cd", line), long);
    assert_eq!(refusal("abc\n\"b\nc\"", line), long);
    // A doubled quote counts as the one it says, and a row's line end
    // counts nothing, `\r\n` as `\n`.
    assert_eq!(rows("\"a\"\"\"\n", line), Ok(1));
    assert_eq!(rows("abcd\r\n", line), Ok(1));
    assert_eq!(
        refusal("abcde\r\n", line),
        Error::on(Kind::RowTooLong { most: 4 }, 1)
    );
    let field = Limits::new().cell_bytes(2);
    assert_eq!(rows("ab,cd", field), Ok(1));
    assert_eq!(
        refusal("ab\nab,cde", field),
        Error::on(Kind::CellTooLong { most: 2 }, 2)
    );
}

#[test]
fn a_quoted_carriage_return_before_the_line_end_is_a_character_of_its_cell() {
    assert_eq!(cells("\"a\r\"\nb"), [vec!["a\r"], vec!["b"]]);
    assert_eq!(cells("\"a\r\"\r\nb"), [vec!["a\r"], vec!["b"]]);
    assert_eq!(cells("a\r\nb"), [vec!["a"], vec!["b"]]);
    // A carriage return that no line feed follows stays where it is.
    assert_eq!(cells("a\r"), [["a\r"]]);
    assert_eq!(cells("a\r,b"), [["a\r", "b"]]);
}

#[test]
fn a_line_end_counts_toward_no_bound_whether_it_is_crlf_or_lf() {
    let row = Limits::new().row_bytes(2);
    let cell = Limits::new().cell_bytes(2);
    for limits in [row, cell] {
        let rows = |text: &str| {
            Reading::new()
                .delimiter(Delimiter::Comma)
                .limits(limits)
                .text(text)
                .map(|table| table.rows().len())
        };
        assert_eq!(rows("ab\n"), Ok(1));
        assert_eq!(rows("ab\r\n"), Ok(1));
        assert_eq!(rows("ab\r\ncd"), Ok(2));
        // A carriage return that is a character of its cell counts.
        assert!(rows("ab\r").is_err());
        assert!(rows("ab\rc").is_err());
        assert!(rows("\"ab\r\"\n").is_err());
    }
}

#[test]
fn a_row_of_more_cells_than_are_read_is_refused_on_its_line() {
    let three = Reading::new()
        .delimiter(Delimiter::Comma)
        .limits(Limits::new().cells(3));
    assert_eq!(
        three.text("a,b,c\nd,e,f").map(|table| table.rows().len()),
        Ok(2)
    );
    assert_eq!(
        three.text("a\nb,c,d,e"),
        Err(Error::on(Kind::TooManyCells { most: 3 }, 2))
    );
    assert_eq!(
        three.text("a,b,c,\nd"),
        Err(Error::on(Kind::TooManyCells { most: 3 }, 1))
    );
    // A delimiter alone makes a cell: a row of commas is many cells.
    assert_eq!(
        three.text(",,,"),
        Err(Error::on(Kind::TooManyCells { most: 3 }, 1))
    );
    // A row of as many bytes as cells is refused for its bytes first.
    let both = Reading::new()
        .delimiter(Delimiter::Comma)
        .limits(Limits::new().cells(3).row_bytes(3));
    assert_eq!(
        both.text("a,b,c"),
        Err(Error::on(Kind::RowTooLong { most: 3 }, 1))
    );
}

#[test]
fn a_file_of_more_cells_than_are_read_is_refused_whole() {
    let five = Reading::new()
        .delimiter(Delimiter::Comma)
        .limits(Limits::new().file_cells(5));
    assert_eq!(
        five.text("a,b\nc,d\ne").map(|table| table.rows().len()),
        Ok(3)
    );
    let whole = Err(Error::whole(Kind::TooManyFileCells { most: 5 }));
    assert_eq!(five.text("a,b\nc,d\ne,f"), whole);
    assert_eq!(five.text("a,b\nc,d\n\n,"), whole);
    // A row past its own cells is named first, on its line.
    let both = Reading::new()
        .delimiter(Delimiter::Comma)
        .limits(Limits::new().cells(2).file_cells(2));
    assert_eq!(
        both.text("a,b,c"),
        Err(Error::on(Kind::TooManyCells { most: 2 }, 1))
    );
}

#[test]
fn nothing_shows_a_cell() {
    let table = Reading::new().text("secret,word\n").unwrap();
    assert_eq!(
        format!("{table:?}"),
        "Table { rows: 1, delimiter: Comma, encoding: Utf8, marked: false }"
    );
    assert_eq!(
        format!("{:?}", table.rows()[0]),
        "Row { line: 1, cells: 2 }"
    );
    assert_eq!(table.clone(), table);
    assert_eq!(Reading::default(), Reading::new());
}
