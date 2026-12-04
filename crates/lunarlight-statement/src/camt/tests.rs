use jiff::civil::Date;

use super::*;
use crate::ceiling::Ceilings;
use crate::model::Entry;
use crate::money::Money;

const ACCOUNT: &str = "NL45LUNA0000000001";

fn options() -> Options {
    Options::in_year(2026)
}

fn document(message: &str, inside: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.02\">\n\
         <{message}>\n<GrpHdr><MsgId>MSG-7</MsgId><CreDtTm>2026-04-06T06:00:00</CreDtTm></GrpHdr>\n\
         {inside}\n</{message}>\n</Document>\n"
    )
}

fn statement_of(inside: &str) -> String {
    document("BkToCstmrStmt", &format!("<Stmt>\n{inside}\n</Stmt>"))
}

fn statements(text: &str) -> Vec<Statement> {
    read(text.as_bytes(), &options()).unwrap()
}

fn one(inside: &str) -> Statement {
    let mut read = statements(&statement_of(inside));
    assert_eq!(read.len(), 1);
    read.remove(0)
}

fn refusal(text: &str) -> Error {
    read(text.as_bytes(), &options()).unwrap_err()
}

fn euros(minor: i64) -> Money {
    Money::new(minor, Currency::EUR).unwrap()
}

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn balance(code: &str, direction: &str, amount: &str, day: &str) -> String {
    format!(
        "<Bal><Tp><CdOrPrtry><Cd>{code}</Cd></CdOrPrtry></Tp><Amt Ccy=\"EUR\">{amount}</Amt>\
         <CdtDbtInd>{direction}</CdtDbtInd><Dt><Dt>{day}</Dt></Dt></Bal>"
    )
}

fn entry(direction: &str, amount: &str, more: &str) -> String {
    format!(
        "<Ntry><Amt Ccy=\"EUR\">{amount}</Amt><CdtDbtInd>{direction}</CdtDbtInd>\
         <BookgDt><Dt>2026-04-03</Dt></BookgDt>{more}</Ntry>"
    )
}

fn moves(statement: &Statement) -> Vec<i64> {
    statement
        .entries
        .iter()
        .map(|entry| entry.amount.minor())
        .collect()
}

#[test]
fn a_statement_states_its_account_balances_period_and_entries() {
    let statement = one(&format!(
        "<Id>STMT-1</Id><ElctrncSeqNb>12</ElctrncSeqNb><LglSeqNb>3</LglSeqNb>\
         <FrToDt><FrDtTm>2026-04-01T00:00:00</FrDtTm><ToDtTm>2026-04-05T23:59:59</ToDtTm></FrToDt>\
         <Acct><Id><IBAN>{ACCOUNT}</IBAN></Id><Ccy>EUR</Ccy><Svcr/></Acct>{}{}{}{}",
        balance("OPBD", "CRDT", "1000.00", "2026-04-01"),
        balance("CLBD", "CRDT", "1237.50", "2026-04-05"),
        entry("DBIT", "12.50", ""),
        entry("CRDT", "250.00", ""),
    ));
    assert_eq!(statement.id.as_deref(), Some("STMT-1"));
    assert_eq!(statement.sequence.as_deref(), Some("12"));
    let account = Account {
        number: ACCOUNT.to_owned(),
        currency: Some(Currency::EUR),
    };
    assert_eq!(statement.account, Some(account));
    assert_eq!(
        statement.period,
        Some(Period {
            from: ymd(2026, 4, 1),
            to: ymd(2026, 4, 5)
        })
    );
    let opening = Balance {
        amount: euros(100_000),
        date: ymd(2026, 4, 1),
    };
    let closing = Balance {
        amount: euros(123_750),
        date: ymd(2026, 4, 5),
    };
    assert_eq!(
        (statement.opening, statement.closing),
        (Some(opening), Some(closing))
    );
    assert_eq!(moves(&statement), [-1250, 25_000]);
    assert_eq!(
        statement.entries[0]
            .raw
            .get("message_id")
            .map(String::as_str),
        Some("MSG-7")
    );
    assert_eq!(statement.remarks.len(), 0);
    assert_eq!(statement.check(), Ok(crate::Verdict::Balanced));
}

#[test]
fn a_statement_that_says_little_states_little() {
    let statement = one("");
    assert_eq!(statement, Statement::default());
    assert_eq!(one("<Acct><Id/></Acct><Id> </Id>"), Statement::default());
}

#[test]
fn the_electronic_sequence_number_stands_before_the_legal_one_in_either_order() {
    let sequence = |inside: &str| one(inside).sequence;
    let both = "<LglSeqNb>3</LglSeqNb><ElctrncSeqNb>12</ElctrncSeqNb>";
    assert_eq!(sequence(both).as_deref(), Some("12"));
    assert_eq!(sequence("<LglSeqNb> 3 </LglSeqNb>").as_deref(), Some("3"));
    assert_eq!(sequence("<Id>x</Id>"), None);
}

#[test]
fn an_account_without_an_iban_is_named_by_its_other_identifier() {
    let statement = one("<Acct><Id><Othr><Id> 4000-12 </Id></Othr></Id></Acct>");
    let account = Account {
        number: "4000-12".to_owned(),
        currency: None,
    };
    assert_eq!(statement.account, Some(account));
    let wrong = statement_of("<Acct><Id><IBAN>X</IBAN></Id>\n<Ccy>EURO</Ccy></Acct>");
    assert_eq!(refusal(&wrong), Error::BadCurrency { line: 7 });
}

#[test]
fn a_period_is_stated_whole_or_not_at_all() {
    assert_eq!(
        one("<FrToDt><FrDtTm>2026-04-01T00:00:00</FrDtTm></FrToDt>").period,
        None
    );
    assert_eq!(
        one("<FrToDt><ToDtTm>2026-04-01T00:00:00</ToDtTm></FrToDt>").period,
        None
    );
    let from = statement_of("<FrToDt><FrDtTm>1 april</FrDtTm></FrToDt>");
    assert_eq!(refusal(&from), Error::BadDate { line: 6 });
    let to = statement_of("<Id>x</Id>\n<FrToDt><ToDtTm>2026-04-31</ToDtTm></FrToDt>");
    assert_eq!(refusal(&to), Error::BadDate { line: 7 });
}

#[test]
fn the_first_opening_and_the_first_closing_balance_are_the_statements_own() {
    let statement = one(&format!(
        "{}{}{}{}{}{}",
        balance("CLAV", "CRDT", "1.00", "2026-04-05"),
        balance("PRCD", "DBIT", "20.00", "2026-03-31"),
        balance("OPBD", "CRDT", "30.00", "2026-04-01"),
        balance("CLBD", "DBIT", "40.00", "2026-04-05"),
        balance("CLBD", "CRDT", "50.00", "2026-04-06"),
        "<Bal><Amt Ccy=\"EUR\">60.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><DtTm>2026-04-07T10:00:00\
         </DtTm></Dt></Bal>",
    ));
    let opening = Balance {
        amount: euros(-2000),
        date: ymd(2026, 3, 31),
    };
    let closing = Balance {
        amount: euros(-4000),
        date: ymd(2026, 4, 5),
    };
    assert_eq!(
        (statement.opening, statement.closing),
        (Some(opening), Some(closing))
    );
    let only_opening = one(&balance("OPBD", "CRDT", "30.00", "2026-04-01"));
    assert_eq!(
        only_opening.opening.map(|opening| opening.amount),
        Some(euros(3000))
    );
    assert_eq!(only_opening.closing, None);
}

#[test]
fn a_balance_that_cannot_be_read_is_refused_with_its_line() {
    let refused = |balance: &str| refusal(&statement_of(&format!("<Id>x</Id>\n{balance}")));
    let amount = "<Amt Ccy=\"EUR\">1.00</Amt>";
    let direction = "<CdtDbtInd>CRDT</CdtDbtInd>";
    let day = "<Dt><Dt>2026-04-01</Dt></Dt>";
    let malformed = format!("<Bal>{direction}{day}</Bal>");
    assert_eq!(refused(&malformed), Error::Malformed { line: 7 });
    assert_eq!(
        refused(&format!("<Bal>{amount}{day}</Bal>")),
        Error::BadDirection { line: 7 }
    );
    assert_eq!(
        refused(&format!("<Bal>{amount}{direction}</Bal>")),
        Error::NoDate { line: 7 }
    );
    let undated = format!("<Bal>{amount}{direction}<Dt/></Bal>");
    assert_eq!(refused(&undated), Error::NoDate { line: 7 });
    let sideways = format!("<Bal>{amount}\n<CdtDbtInd>?</CdtDbtInd>{day}</Bal>");
    assert_eq!(refused(&sideways), Error::BadDirection { line: 8 });
    let currency = format!("<Bal>\n\n<Amt Ccy=\"E\">1.00</Amt>{direction}{day}</Bal>");
    assert_eq!(refused(&currency), Error::BadCurrency { line: 9 });
    let figure = format!("<Bal><Amt Ccy=\"EUR\">1.005</Amt>{direction}{day}</Bal>");
    assert_eq!(refused(&figure), Error::BadAmount { line: 7 });
    let wrong_day = format!("<Bal>{amount}{direction}\n<Dt><Dt>gisteren</Dt></Dt></Bal>");
    assert_eq!(refused(&wrong_day), Error::BadDate { line: 8 });
}

#[test]
fn entries_that_are_not_booked_are_left_out_and_counted() {
    let statement = one(&format!(
        "{}{}{}{}",
        entry("DBIT", "1.00", "<Sts>PDNG</Sts>"),
        entry("DBIT", "2.00", "<Sts>BOOK</Sts>"),
        entry("CRDT", "4.00", "<Sts><Cd>INFO</Cd></Sts>"),
        entry("CRDT", "8.00", ""),
    ));
    assert_eq!(moves(&statement), [-200, 800]);
    assert_eq!(statement.remarks, [Remark::NotBooked { count: 2 }]);
    let pending = one(&entry("DBIT", "1.00", "<Sts>PDNG</Sts>"));
    assert_eq!(pending.remarks, [Remark::NotBooked { count: 1 }]);
}

#[test]
fn a_batch_is_filed_as_its_transactions() {
    let details = "<NtryDtls><TxDtls><Amt Ccy=\"EUR\">1.00</Amt></TxDtls>\
                   <TxDtls><Amt Ccy=\"EUR\">2.00</Amt></TxDtls></NtryDtls>";
    let statement = one(&format!(
        "{}{}",
        entry("CRDT", "3.00", details),
        entry("DBIT", "5.00", "")
    ));
    assert_eq!(moves(&statement), [100, 200, -500]);
}

#[test]
fn an_entry_that_cannot_be_read_refuses_the_file_with_its_line() {
    let text = statement_of(&format!(
        "{}\n<Ntry><Amt Ccy=\"EUR\">1.00</Amt></Ntry>",
        entry("CRDT", "1.00", "")
    ));
    assert_eq!(refusal(&text), Error::BadDirection { line: 7 });
}

#[test]
fn every_statement_of_a_message_is_read_with_the_messages_identifier() {
    let text = document(
        "BkToCstmrStmt",
        &format!(
            "<Stmt><Id>A</Id>{}</Stmt><Stmt><Id>B</Id>{}{}</Stmt>",
            entry("CRDT", "1.00", ""),
            entry("CRDT", "2.00", ""),
            entry("DBIT", "3.00", ""),
        ),
    );
    let read = statements(&text);
    assert_eq!(read.len(), 2);
    assert_eq!(
        (read[0].id.as_deref(), read[1].id.as_deref()),
        (Some("A"), Some("B"))
    );
    assert_eq!(
        (moves(&read[0]), moves(&read[1])),
        (vec![100], vec![200, -300])
    );
    let message = |entry: &Entry| entry.raw.get("message_id").cloned();
    assert_eq!(message(&read[1].entries[1]).as_deref(), Some("MSG-7"));
}

#[test]
fn a_report_and_a_notification_are_read_as_a_statement_is() {
    let report = document(
        "BkToCstmrAcctRpt",
        &format!("<Rpt><Id>R</Id>{}</Rpt>", entry("CRDT", "1.00", "")),
    );
    assert_eq!(statements(&report)[0].id.as_deref(), Some("R"));
    assert_eq!(moves(&statements(&report)[0]), [100]);
    let notification = document(
        "BkToCstmrDbtCdtNtfctn",
        &format!("<Ntfctn><Id>N</Id>{}</Ntfctn>", entry("DBIT", "1.00", "")),
    );
    assert_eq!(statements(&notification)[0].id.as_deref(), Some("N"));
    assert_eq!(moves(&statements(&notification)[0]), [-100]);
}

#[test]
fn a_message_without_a_statement_is_a_file_of_none() {
    assert_eq!(statements(&document("BkToCstmrStmt", "")).len(), 0);
    let headless = "<Document><BkToCstmrStmt><Stmt><Id>x</Id></Stmt></BkToCstmrStmt></Document>";
    assert_eq!(statements(headless)[0].id.as_deref(), Some("x"));
    let twice = "<Document><BkToCstmrStmt><GrpHdr><MsgId>FIRST</MsgId></GrpHdr><Extra><MsgId>\
                 SECOND</MsgId></Extra><Stmt><Ntry><Amt Ccy=\"EUR\">1</Amt><CdtDbtInd>CRDT\
                 </CdtDbtInd><ValDt><Dt>2026-04-01</Dt></ValDt></Ntry></Stmt></BkToCstmrStmt>\
                 </Document>";
    let entry = &statements(twice)[0].entries[0];
    assert_eq!(
        entry.raw.get("message_id").map(String::as_str),
        Some("FIRST")
    );
}

#[test]
fn prefixes_a_byte_order_mark_and_surrounding_space_change_nothing() {
    let text = "\u{FEFF}  \n<ns2:Document xmlns:ns2=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.08\">\
                <ns2:BkToCstmrStmt><ns2:Stmt><ns2:Id>P</ns2:Id></ns2:Stmt></ns2:BkToCstmrStmt>\
                </ns2:Document>";
    assert_eq!(statements(text)[0].id.as_deref(), Some("P"));
}

#[test]
fn a_file_that_is_not_one_of_the_three_messages_is_not_this_format() {
    assert_eq!(
        refusal("Datum,Naam,Bedrag\n01-04-2026,Kiosk,-1.00\n"),
        Error::NotThisFormat
    );
    assert_eq!(refusal(""), Error::NotThisFormat);
    assert_eq!(refusal("  \n "), Error::NotThisFormat);
    assert_eq!(refusal("<html><body/></html>"), Error::NotThisFormat);
    assert_eq!(
        refusal("<Document><CstmrCdtTrfInitn/></Document>"),
        Error::NotThisFormat
    );
    assert_eq!(refusal("<Document/>"), Error::NotThisFormat);
    assert_eq!(refusal("<?xml version=\"1.0\"?>"), Error::NotThisFormat);
    assert_eq!(
        refusal("<BkToCstmrStmt><Stmt/></BkToCstmrStmt>"),
        Error::NotThisFormat
    );
    let nested = "<Document><BkToCstmrStmt></BkToCstmrStmt><Stmt><Id>x</Id></Stmt></Document>";
    assert_eq!(refusal(nested), Error::NotThisFormat);
}

#[test]
fn bytes_that_are_not_utf_8_are_not_text() {
    let mut bytes = statement_of("<Id>Caf").into_bytes();
    bytes.extend_from_slice(b"\xE9</Id>");
    assert_eq!(read(&bytes, &options()), Err(Error::NotText));
}

#[test]
fn a_document_type_and_an_entity_it_would_declare_are_refused() {
    let typed = "<?xml version=\"1.0\"?>\n<!DOCTYPE Document [<!ENTITY a \"aaaa\">]>\n\
                 <Document><BkToCstmrStmt><Stmt><Id>&a;</Id></Stmt></BkToCstmrStmt></Document>";
    assert_eq!(refusal(typed), Error::Dtd { line: 2 });
    assert_eq!(
        refusal(&statement_of("<Id>&a;</Id>")),
        Error::Entity { line: 6 }
    );
    assert_eq!(
        one("<Id>Jansen &amp; Zn</Id>").id.as_deref(),
        Some("Jansen & Zn")
    );
}

#[test]
fn a_document_that_is_cut_off_is_malformed() {
    let whole = statement_of(&entry("CRDT", "1.00", ""));
    let cut = whole.split_at(whole.len() - 30).0;
    assert_eq!(refusal(cut), Error::Malformed { line: 7 });
    assert_eq!(
        refusal("<Document><BkToCstmrStmt>"),
        Error::Malformed { line: 1 }
    );
}

#[test]
fn the_ceilings_are_held() {
    let two = statement_of(&format!(
        "{}{}",
        entry("CRDT", "1.00", ""),
        entry("CRDT", "2.00", "<Sts>PDNG</Sts>")
    ));
    let with = |ceilings: Ceilings| {
        read(
            two.as_bytes(),
            &Options {
                ceilings,
                year: 2026,
            },
        )
    };
    let entries = with(Ceilings {
        entries: 1,
        ..Ceilings::default()
    });
    assert_eq!(entries, Err(Error::TooManyEntries { limit: 1 }));
    let exact = with(Ceilings {
        entries: 2,
        ..Ceilings::default()
    });
    assert_eq!(exact.map(|read| read.len()), Ok(1));
    let bytes = with(Ceilings {
        bytes: 100,
        ..Ceilings::default()
    });
    assert_eq!(bytes, Err(Error::TooLarge { limit: 100 }));
    let depth = with(Ceilings {
        depth: 4,
        ..Ceilings::default()
    });
    assert_eq!(depth, Err(Error::TooDeep { limit: 4 }));
    let deep_enough = with(Ceilings {
        depth: 6,
        ..Ceilings::default()
    });
    assert_eq!(deep_enough.map(|read| read.len()), Ok(1));
    let field = with(Ceilings {
        field: 3,
        ..Ceilings::default()
    });
    assert_eq!(field, Err(Error::FieldTooLong { line: 4, limit: 3 }));
}

#[test]
fn bytes_that_are_no_statement_never_panic() {
    let whole = statement_of(&format!(
        "<Acct><Id><IBAN>{ACCOUNT}</IBAN></Id></Acct>{}{}",
        balance("OPBD", "CRDT", "1.00", "2026-04-01"),
        entry(
            "DBIT",
            "1.00",
            "<NtryDtls><TxDtls><Amt Ccy=\"EUR\">1.00</Amt></TxDtls></NtryDtls>"
        ),
    ))
    .into_bytes();
    let alphabet = b"<>/&;\"= !-[]?0123456789.ADCIYNtryBl\xE9\n";
    let mut seed: u32 = 0x9E37_79B9;
    let mut next = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    for _ in 0..600 {
        let mut bytes = whole.clone();
        for _ in 0..3 {
            let at = next() % bytes.len();
            bytes[at] = alphabet[next() % alphabet.len()];
        }
        bytes.truncate(bytes.len() - next() % 40);
        let _ = read(&bytes, &options());
    }
}
