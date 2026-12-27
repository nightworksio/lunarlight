use lunarlight_testkit::Seeded;

use super::*;

fn of(text: &str) -> Option<Format> {
    detect(text.as_bytes())
}

const CAMT: &str = "<?xml version=\"1.0\"?>\n<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:";
const ASN_ROW: &str = "03-04-2026,NL45LUNA0000000001,,,,,,EUR,1000.00,EUR,-12.50,03-04-2026,02-04-2026,1,INC,5,,'x',4";

#[test]
fn every_format_has_its_own_name_and_is_found_by_it() {
    let names: Vec<&str> = Format::ALL.iter().map(|format| format.name()).collect();
    let expected = [
        "camt052",
        "camt053",
        "camt054",
        "mt940",
        "coda",
        "paypal-csv",
        "asn-csv",
        "ing-nl-csv",
        "n26-csv",
        "revolut-csv",
    ];
    assert_eq!(names, expected);
    for format in Format::ALL {
        assert_eq!(Format::named(format.name()), Some(format));
        assert_eq!(format.to_string(), format.name());
        let written = serde_json::to_string(&format).unwrap();
        assert_eq!(written, format!("\"{}\"", format.name()));
    }
    assert_eq!(Format::named("MT940"), None);
    assert_eq!(Format::named(""), None);
}

#[test]
fn a_format_is_read_from_its_name_and_a_name_there_is_not_is_refused_quoted() {
    for format in Format::ALL {
        assert_eq!(format.name().parse(), Ok(format));
    }
    for (name, said, meant) in [
        (
            "MT940",
            r#"there is no format "MT940"; did you mean "mt940"?"#,
            Some(Format::Mt940),
        ),
        (
            "paypal_csv",
            r#"there is no format "paypal_csv"; did you mean "paypal-csv"?"#,
            Some(Format::PaypalCsv),
        ),
        ("pdf", r#"there is no format "pdf""#, None),
        (
            "mt940\n\u{200b}\"\\",
            r#"there is no format "mt940\n\u{200b}\"\\""#,
            None,
        ),
        ("", r#"there is no format """#, None),
    ] {
        let refused = name.parse::<Format>().unwrap_err();
        assert_eq!(refused.kind(), "no_such_format");
        assert_eq!(refused.name(), name);
        assert_eq!(refused.meant(), meant);
        assert_eq!(refused.to_string(), said);
        let json = lunarlight_said::Says::said(&refused).json();
        assert!(json.contains(r#""name":null"#), "{json}");
    }
}

#[test]
fn a_camt_document_is_told_by_its_namespace() {
    assert_eq!(
        of(&format!("{CAMT}camt.052.001.02\">")),
        Some(Format::Camt052)
    );
    assert_eq!(
        of(&format!("{CAMT}camt.053.001.08\">")),
        Some(Format::Camt053)
    );
    assert_eq!(
        of(&format!("\u{FEFF}  {CAMT}camt.054.001.02\">")),
        Some(Format::Camt054)
    );
    // The namespace decides, whatever the document goes on to hold.
    let odd = format!("{CAMT}camt.052.001.02\"><BkToCstmrStmt>");
    assert_eq!(of(&odd), Some(Format::Camt052));
    assert_eq!(
        of(&format!("{CAMT}pain.001.001.03\"><CstmrCdtTrfInitn>")),
        None
    );
    assert_eq!(of("<html><body>camt</body></html>"), None);
}

#[test]
fn a_camt_document_without_a_namespace_is_told_by_its_message() {
    assert_eq!(of("<Document><BkToCstmrAcctRpt>"), Some(Format::Camt052));
    assert_eq!(of("<Document><BkToCstmrStmt>"), Some(Format::Camt053));
    assert_eq!(
        of("<Document><ns:BkToCstmrDbtCdtNtfctn>"),
        Some(Format::Camt054)
    );
}

#[test]
fn an_mt940_file_is_told_by_its_statement_reference() {
    assert_eq!(of(":20:REF\n:25:ACCOUNT\n"), Some(Format::Mt940));
    assert_eq!(
        of("{1:F01LUNANL2AXXXX0000000000}{2:I940LUNANL2AXXXXN}{4:\r\n  :20:REF\r\n"),
        Some(Format::Mt940)
    );
    assert_eq!(of(":25:ACCOUNT\n:61:x\n"), None);
    assert_eq!(of("about :20: in a sentence\n"), None);
}

#[test]
fn a_coda_file_is_told_by_a_first_line_that_is_a_header_of_version_two() {
    let header = format!("0{}2", " ".repeat(126));
    assert_eq!(of(&format!("{header}\n1")), Some(Format::Coda));
    assert_eq!(of(&format!("\n{header}\r\n")), Some(Format::Coda));
    assert_eq!(of(&format!("1{}", " ".repeat(127))), None);
    assert_eq!(of(&format!("0{}", " ".repeat(126))), None);
    assert_eq!(of(&format!("0{}", " ".repeat(128))), None);
    assert_eq!(of(&format!("0{}1", " ".repeat(126))), None);
    assert_eq!(of(&format!("0{}2", " ".repeat(127))), None);
}

#[test]
fn a_csv_is_told_by_its_first_row() {
    let paypal = "\"Datum\",\"Tijd\",\"Tijdzone\",\"Naam\",\"Omschrijving\",\"Valuta\",\"Bruto \",\
                  \"Transactiereferentie\",\"Reference Txn ID\"\n";
    assert_eq!(of(paypal), Some(Format::PaypalCsv));
    let ing = "\n\"Datum\",\"Naam / Omschrijving\",\"Rekening\",\"Af Bij\",\"Bedrag (EUR)\"\n";
    assert_eq!(of(ing), Some(Format::IngNlCsv));
    assert_eq!(
        of("Booking Date,Partner Name,Amount (EUR)\n"),
        Some(Format::N26Csv)
    );
    let revolut =
        "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State\n";
    assert_eq!(of(revolut), Some(Format::RevolutCsv));
    assert_eq!(
        of("Datum,Je rekening,Tegenrekening\n"),
        Some(Format::AsnCsv)
    );
    assert_eq!(of(ASN_ROW), Some(Format::AsnCsv));
    assert_eq!(of(&format!("{ASN_ROW},\n")), Some(Format::AsnCsv));
}

#[test]
fn a_file_of_no_format_this_crate_reads_is_none() {
    assert_eq!(of(""), None);
    assert_eq!(of(" \n\n"), None);
    assert_eq!(of("Date,Amount\n2026-04-03,1.00\n"), None);
    assert_eq!(of("\"Date\",\"Reference Txn ID\"\n"), None);
    assert_eq!(of("\"never closed\n"), None);
    assert_eq!(detect(b"\xFF\xFE\x00\x01"), None);
    // A row of the right width is not ASN's without its day and amount.
    assert_eq!(
        of(&ASN_ROW.replace("03-04-2026,NL45", "2026-04-03,NL45")),
        None
    );
    assert_eq!(of(&ASN_ROW.replace("-12.50", "-12,50")), None);
    assert_eq!(of(&ASN_ROW.replace(",'x',4", ",'x'")), None);
}

#[test]
fn only_the_start_of_a_file_is_looked_at() {
    let late = format!("{}\n:20:REF\n", "x".repeat(HEAD));
    assert_eq!(of(&late), None);
    let early = format!(":20:REF\n{}", "x".repeat(HEAD));
    assert_eq!(of(&early), Some(Format::Mt940));
    // A file as long as the head is all of it, and its last line is whole.
    let filled = format!("{}\n:20:REF", "x".repeat(HEAD - 8));
    assert_eq!(filled.len(), HEAD);
    assert_eq!(of(&filled), Some(Format::Mt940));
    // A header cut by the end of the head is not judged by its half.
    let padding = " ".repeat(HEAD - 30);
    let cut = format!("Booking Date,Partner Name,{padding}Amount (EUR)\n2026-04-03,x,1.00\n");
    assert_eq!(of(&cut), None);
    let whole = format!(
        "Booking Date,Partner Name,Amount (EUR)\n{}\n",
        "y".repeat(HEAD)
    );
    assert_eq!(of(&whole), Some(Format::N26Csv));
    let endless = format!(
        "Booking Date,Partner Name,Amount (EUR),{}",
        "z".repeat(HEAD)
    );
    assert_eq!(of(&endless), Some(Format::N26Csv));
}

#[test]
fn a_file_is_read_as_the_format_it_is_detected_to_be() {
    let options = Options::in_year(2026);
    let mt940 = b":20:S\n:25:NL45LUNA0000000001\n:60F:C260401EUR1,00\n:61:260402C1,00NTRFA\n";
    let (format, statements) = read(mt940, &options).unwrap();
    assert_eq!((format, statements[0].entries.len()), (Format::Mt940, 1));
    assert_eq!(read(b"Date,Amount\n", &options), Err(Error::NotThisFormat));
    assert_eq!(
        read(b":20:S\n:61:260402C1,00NTRFA\n", &options),
        Err(Error::NoAccount { line: 2 })
    );
}

#[test]
fn each_format_reads_with_its_own_reader() {
    let options = Options::in_year(2026);
    let camt = b"<Document><BkToCstmrStmt><Stmt><Id>A</Id></Stmt></BkToCstmrStmt></Document>";
    for format in [Format::Camt052, Format::Camt053, Format::Camt054] {
        let read = format.read(camt, &options).unwrap();
        assert_eq!(read[0].id.as_deref(), Some("A"));
    }
    // A header alone is CODA, and a statement that was cut short.
    let coda = format!("0{}2\n", " ".repeat(126));
    assert_eq!(
        Format::Coda.read(coda.as_bytes(), &options),
        Err(Error::Malformed { line: 1 })
    );
    let paypal =
        b"Datum,Tijd,Tijdzone,Omschrijving,Valuta,Bruto,Transactiereferentie,Reference Txn ID\n";
    assert_eq!(
        Format::PaypalCsv
            .read(paypal, &options)
            .map(|read| read.len()),
        Ok(1)
    );
    let asn = Format::AsnCsv.read(ASN_ROW.as_bytes(), &options).unwrap();
    assert_eq!(asn[0].entries[0].amount.minor(), -1250);
    let ing =
        b"Datum,Naam / Omschrijving,Rekening,Tegenrekening,Af Bij,Bedrag (EUR),Mededelingen\n";
    assert_eq!(Format::IngNlCsv.read(ing, &options), Ok(Vec::new()));
    let n26 = b"Booking Date,Value Date,Partner Name,Partner Iban,Payment Reference,Amount (EUR)\n";
    assert_eq!(Format::N26Csv.read(n26, &options), Ok(Vec::new()));
    let revolut = b"Type,Started Date,Completed Date,Description,Amount,Fee,Currency,State\n";
    assert_eq!(Format::RevolutCsv.read(revolut, &options), Ok(Vec::new()));
    for format in Format::ALL {
        assert!(
            format.read(b"neither\x00this,nor that", &options).is_err(),
            "{format}"
        );
    }
}

#[test]
fn bytes_of_no_format_never_panic() {
    let alphabet = b"<>:20,\"\n0 DatumJerking-.'\xE9\xFF";
    let mut seeded = Seeded::new(0x9E37_79B9);
    for _ in 0..2000 {
        let mut bytes = Vec::new();
        for _ in 0..24 {
            bytes.push(alphabet[seeded.below(alphabet.len())]);
        }
        let _ = detect(&bytes);
        let _ = read(&bytes, &Options::in_year(2026));
    }
}

/// `text` as UTF-16 with the low byte first, after its byte order mark.
fn utf16(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().flat_map(u16::to_le_bytes);
    [0xFF, 0xFE].into_iter().chain(units).collect()
}

#[test]
fn an_export_in_utf16_is_told_by_its_header() {
    let header = "\"Datum\",\"Naam / Omschrijving\",\"Rekening\",\"Tegenrekening\",\"Code\",\"Af Bij\",\"Bedrag (EUR)\",\"Mutatiesoort\",\"Mededelingen\"\r\n";
    assert_eq!(detect(&utf16(header)), Some(Format::IngNlCsv));
    // A head cut through a surrogate pair is read without its first half.
    // The mark and the units before the pair fill the head but its last unit.
    let before = (HEAD - 4) / 2 - header.len();
    let long = format!("{header}{}\u{1F469}\r\n", "a".repeat(before));
    let bytes = utf16(&long);
    assert_eq!(bytes.get(HEAD - 2..HEAD), Some(&[0x3D, 0xD8][..]));
    assert_eq!(detect(&bytes), Some(Format::IngNlCsv));
    // UTF-16 that is not text is no format, cut or not.
    assert_eq!(detect(b"\xFF\xFE\x00\xD8"), None);
    let mut broken = utf16(&long);
    broken.truncate(HEAD + 1);
    broken.splice(4..6, [0x00, 0xDC]);
    assert_eq!(detect(&broken), None);
}
