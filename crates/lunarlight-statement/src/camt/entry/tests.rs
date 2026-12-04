use std::collections::BTreeMap;

use jiff::civil::Date;

use super::super::xml::{Piece, Source};
use super::*;
use crate::ceiling::Ceilings;

const HEAD: &str = "<Amt Ccy=\"EUR\">12.50</Amt><CdtDbtInd>DBIT</CdtDbtInd>\
                    <BookgDt><Dt>2026-04-03</Dt></BookgDt>";

fn node(text: &str) -> Node {
    let ceilings = Ceilings::default();
    let mut source = Source::new(text, &ceilings);
    let Ok(Piece::Open(root)) = source.piece() else {
        panic!("the text opens with an element");
    };
    source.subtree(root).unwrap()
}

fn attempt(inside: &str) -> Result<Option<Vec<Entry>>, Error> {
    let text = format!("<Ntry>{inside}</Ntry>");
    read(
        &node(&text),
        &Context {
            text: &text,
            message: Some("MSG-1"),
        },
    )
}

fn entries(inside: &str) -> Vec<Entry> {
    attempt(inside).unwrap().unwrap()
}

fn one(inside: &str) -> Entry {
    let mut read = entries(inside);
    assert_eq!(read.len(), 1);
    read.remove(0)
}

fn detailed(detail: &str) -> Entry {
    one(&format!(
        "{HEAD}<NtryDtls><TxDtls>{detail}</TxDtls></NtryDtls>"
    ))
}

fn euros(minor: i64) -> Money {
    Money::new(minor, Currency::EUR).unwrap()
}

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn raw(entry: &Entry) -> Vec<(&str, &str)> {
    entry
        .raw
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

fn party(name: Option<&str>, account: Option<&str>, bic: Option<&str>) -> Counterparty {
    let owned = |text: Option<&str>| text.map(str::to_owned);
    Counterparty {
        name: owned(name),
        account: owned(account),
        bic: owned(bic),
    }
}

#[test]
fn an_entry_states_its_amount_its_days_its_reference_and_its_code() {
    let entry = one(
        "<NtryRef>7</NtryRef><Amt Ccy=\"EUR\">12.50</Amt><CdtDbtInd>CRDT</CdtDbtInd>\
         <RvslInd>false</RvslInd><Sts>BOOK</Sts><BookgDt><Dt>2026-04-03</Dt></BookgDt>\
         <ValDt><Dt>2026-04-02</Dt></ValDt><AcctSvcrRef> BANK-1 </AcctSvcrRef>\
         <BkTxCd><Domn><Cd>PMNT</Cd><Fmly><Cd>RCDT</Cd><SubFmlyCd>ESCT</SubFmlyCd></Fmly></Domn>\
         <Prtry><Cd>N196</Cd></Prtry></BkTxCd><AddtlNtryInf>Overboeking</AddtlNtryInf>",
    );
    assert_eq!(entry.amount, euros(1250));
    assert_eq!(entry.direction, Direction::Credit);
    assert_eq!(entry.booked, ymd(2026, 4, 3));
    assert_eq!(entry.value_date, Some(ymd(2026, 4, 2)));
    assert_eq!(entry.bank_reference.as_deref(), Some("BANK-1"));
    assert_eq!(entry.kind.as_deref(), Some("PMNT/RCDT/ESCT"));
    assert_eq!(entry.settled, None);
    assert_eq!(entry.counterparty, None);
    assert_eq!(entry.remittance, None);
    assert_eq!(entry.end_to_end_id, None);
    let expected = [
        ("additional_entry_info", "Overboeking"),
        ("entry_reference", "7"),
        ("message_id", "MSG-1"),
        ("proprietary_code", "N196"),
        ("reversal", "false"),
        ("status", "BOOK"),
    ];
    assert_eq!(raw(&entry), expected);
}

#[test]
fn an_entry_without_a_message_or_anything_extra_has_nothing_in_raw() {
    let text = format!("<Ntry>{HEAD}</Ntry>");
    let read = read(
        &node(&text),
        &Context {
            text: &text,
            message: None,
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(read[0].raw, BTreeMap::new());
    assert_eq!(read[0].amount, euros(-1250));
    assert_eq!(read[0].direction, Direction::Debit);
    assert_eq!(read[0].kind, None);
}

#[test]
fn an_entry_that_is_pending_or_for_information_is_not_booked() {
    assert_eq!(attempt(&format!("{HEAD}<Sts>PDNG</Sts>")), Ok(None));
    assert_eq!(attempt(&format!("{HEAD}<Sts>INFO</Sts>")), Ok(None));
    assert_eq!(
        attempt(&format!("{HEAD}<Sts><Cd>PDNG</Cd></Sts>")),
        Ok(None)
    );
    // What is not booked is not read either: the bank may still change it.
    assert_eq!(attempt("<Sts>PDNG</Sts>"), Ok(None));
    let booked = one(&format!("{HEAD}<Sts>\n<Cd>BOOK</Cd>\n</Sts>"));
    assert_eq!(booked.raw.get("status").map(String::as_str), Some("BOOK"));
    assert_eq!(one(&format!("{HEAD}<Sts>pdng</Sts>")).amount, euros(-1250));
}

#[test]
fn an_entry_is_booked_on_its_booking_date_or_else_its_value_date() {
    let amount = "<Amt Ccy=\"EUR\">1</Amt><CdtDbtInd>CRDT</CdtDbtInd>";
    let valued = one(&format!(
        "{amount}<ValDt><DtTm>2026-04-02T23:59:00+02:00</DtTm></ValDt>"
    ));
    assert_eq!(
        (valued.booked, valued.value_date),
        (ymd(2026, 4, 2), Some(ymd(2026, 4, 2)))
    );
    let booked = one(&format!("{amount}<BookgDt><Dt>2026-04-03</Dt></BookgDt>"));
    assert_eq!((booked.booked, booked.value_date), (ymd(2026, 4, 3), None));
    assert_eq!(attempt(amount), Err(Error::NoDate { line: 1 }));
    let blank = format!("{amount}<BookgDt><Dt> </Dt></BookgDt><ValDt/>");
    assert_eq!(attempt(&blank), Err(Error::NoDate { line: 1 }));
    let wrong = format!("{amount}\n<BookgDt><Dt>03-04-2026</Dt></BookgDt>");
    assert_eq!(attempt(&wrong), Err(Error::BadDate { line: 2 }));
    let wrong = format!("{amount}\n\n<ValDt><Dt>2026-02-30</Dt></ValDt>");
    assert_eq!(attempt(&wrong), Err(Error::BadDate { line: 3 }));
}

#[test]
fn an_entry_that_does_not_say_how_much_or_which_way_is_refused() {
    let day = "<BookgDt><Dt>2026-04-03</Dt></BookgDt>";
    let refused = |inside: &str| attempt(&format!("\n{inside}{day}")).unwrap_err();
    assert_eq!(
        refused("<CdtDbtInd>CRDT</CdtDbtInd>"),
        Error::Malformed { line: 1 }
    );
    assert_eq!(
        refused("<Amt Ccy=\"EUR\">1</Amt>"),
        Error::BadDirection { line: 1 }
    );
    let sideways = "<Amt Ccy=\"EUR\">1</Amt><CdtDbtInd>BOTH</CdtDbtInd>";
    assert_eq!(refused(sideways), Error::BadDirection { line: 2 });
    let direction = "<CdtDbtInd> CRDT </CdtDbtInd>";
    assert_eq!(
        refused(&format!("<Amt>1</Amt>{direction}")),
        Error::BadCurrency { line: 2 }
    );
    let euro = format!("<Amt Ccy=\"EURO\">1</Amt>{direction}");
    assert_eq!(refused(&euro), Error::BadCurrency { line: 2 });
    let comma = format!("<Amt Ccy=\"EUR\">1,00</Amt>{direction}");
    assert_eq!(refused(&comma), Error::BadAmount { line: 2 });
    let huge = format!("<Amt Ccy=\"EUR\">99999999999999999.00</Amt>{direction}");
    assert_eq!(refused(&huge), Error::AmountOutOfRange { line: 2 });
}

#[test]
fn an_entry_of_nothing_still_points_the_way_the_file_says() {
    let debit = one("<Amt Ccy=\"EUR\">0.00</Amt><CdtDbtInd>DBIT</CdtDbtInd>\
                     <BookgDt><Dt>2026-04-03</Dt></BookgDt>");
    assert_eq!(
        (debit.amount, debit.direction),
        (euros(0), Direction::Debit)
    );
}

#[test]
fn a_code_is_as_much_of_the_domain_as_the_file_states_or_else_the_banks_own() {
    let coded = |code: &str| one(&format!("{HEAD}<BkTxCd>{code}</BkTxCd>")).kind;
    assert_eq!(coded("<Domn><Cd>PMNT</Cd></Domn>").as_deref(), Some("PMNT"));
    let family = "<Domn><Cd>PMNT</Cd><Fmly><Cd>ICDT</Cd></Fmly></Domn>";
    assert_eq!(coded(family).as_deref(), Some("PMNT/ICDT"));
    assert_eq!(
        coded("<Prtry><Cd>N196</Cd></Prtry>").as_deref(),
        Some("N196")
    );
    assert_eq!(coded("<Domn><Cd> </Cd></Domn>"), None);
}

#[test]
fn the_details_of_a_single_transaction_describe_the_entry() {
    let entry = detailed(
        "<Refs><AcctSvcrRef>TX-BANK</AcctSvcrRef><InstrId>I-1</InstrId>\
         <EndToEndId>E2E-1</EndToEndId><TxId>T-1</TxId><MndtId>M-1</MndtId>\
         <PmtInfId>P-1</PmtInfId></Refs>\
         <RltdPties><Dbtr><Nm>Wij Zelf</Nm></Dbtr><Cdtr><Nm> Tuinvereniging De Spade </Nm></Cdtr>\
         <CdtrAcct><Id><IBAN>NL18LUNA0000000002</IBAN></Id></CdtrAcct></RltdPties>\
         <RltdAgts><CdtrAgt><FinInstnId><BICFI>LUNANL2A</BICFI></FinInstnId></CdtrAgt></RltdAgts>\
         <RmtInf><Ustrd>Contributie </Ustrd><Ustrd>  april\n2026</Ustrd>\
         <Strd><CdtrRefInf><Ref>RF18LUNA</Ref></CdtrRefInf><AddtlRmtInf>lid 42</AddtlRmtInf></Strd>\
         </RmtInf><AddtlTxInf>Incasso</AddtlTxInf>",
    );
    assert_eq!(entry.amount, euros(-1250));
    assert_eq!(entry.settled, None);
    assert_eq!(entry.end_to_end_id.as_deref(), Some("E2E-1"));
    assert_eq!(entry.bank_reference.as_deref(), Some("TX-BANK"));
    assert_eq!(
        entry.counterparty,
        Some(party(
            Some("Tuinvereniging De Spade"),
            Some("NL18LUNA0000000002"),
            Some("LUNANL2A")
        ))
    );
    assert_eq!(entry.remittance.as_deref(), Some("Contributie april 2026"));
    let expected = [
        ("additional_remittance_info", "lid 42"),
        ("additional_transaction_info", "Incasso"),
        ("instruction_id", "I-1"),
        ("mandate_id", "M-1"),
        ("message_id", "MSG-1"),
        ("payment_information_id", "P-1"),
        ("structured_reference", "RF18LUNA"),
        ("transaction_id", "T-1"),
    ];
    assert_eq!(raw(&entry), expected);
}

#[test]
fn the_entrys_own_bank_reference_stands_before_the_transactions() {
    let entry = one(&format!(
        "{HEAD}<AcctSvcrRef>ENTRY</AcctSvcrRef>\
         <NtryDtls><TxDtls><Refs><AcctSvcrRef>TX</AcctSvcrRef></Refs></TxDtls></NtryDtls>"
    ));
    assert_eq!(entry.bank_reference.as_deref(), Some("ENTRY"));
}

#[test]
fn a_placeholder_end_to_end_reference_and_an_empty_remittance_state_nothing() {
    let entry = detailed(
        "<Refs><EndToEndId>NOTPROVIDED</EndToEndId></Refs><RmtInf><Ustrd> </Ustrd></RmtInf>",
    );
    assert_eq!(
        (entry.end_to_end_id, entry.remittance, entry.counterparty),
        (None, None, None)
    );
    let structured =
        detailed("<RmtInf><Strd><CdtrRefInf><Ref>RF18</Ref></CdtrRefInf></Strd></RmtInf>");
    assert_eq!(structured.remittance, None);
}

#[test]
fn the_counterparty_is_the_debtor_of_a_credit_and_the_creditor_of_a_debit() {
    let parties = "<RltdPties><Dbtr><Nm>Debtor</Nm></Dbtr><DbtrAcct><Id><IBAN>NL88LUNA0000000003\
                   </IBAN></Id></DbtrAcct><Cdtr><Nm>Creditor</Nm></Cdtr><CdtrAcct><Id><Othr>\
                   <Id> 4000-12 </Id></Othr></Id></CdtrAcct></RltdPties><RltdAgts><DbtrAgt>\
                   <FinInstnId><BIC>DEBTNL2A</BIC></FinInstnId></DbtrAgt><CdtrAgt><FinInstnId>\
                   <BIC>CREDNL2A</BIC></FinInstnId></CdtrAgt></RltdAgts>";
    let debit = detailed(parties);
    assert_eq!(
        debit.counterparty,
        Some(party(Some("Creditor"), Some("4000-12"), Some("CREDNL2A")))
    );
    let credit = one(&format!(
        "<Amt Ccy=\"EUR\">1</Amt><CdtDbtInd>CRDT</CdtDbtInd><ValDt><Dt>2026-04-02</Dt></ValDt>\
         <NtryDtls><TxDtls>{parties}</TxDtls></NtryDtls>"
    ));
    let expected = Some(party(
        Some("Debtor"),
        Some("NL88LUNA0000000003"),
        Some("DEBTNL2A"),
    ));
    assert_eq!(credit.counterparty, expected);
}

#[test]
fn the_ultimate_party_names_the_counterparty_where_the_direct_one_is_not_named() {
    let ultimate = detailed(
        "<RltdPties><UltmtCdtr><Pty><Nm>Winkel</Nm></Pty></UltmtCdtr>\
         <UltmtDbtr><Nm>Wij</Nm></UltmtDbtr></RltdPties>",
    );
    assert_eq!(
        ultimate.counterparty,
        Some(party(Some("Winkel"), None, None))
    );
    let direct = detailed(
        "<RltdPties><Cdtr><Pty><Nm>Betaaldienst</Nm></Pty></Cdtr>\
         <UltmtCdtr><Nm>Winkel</Nm></UltmtCdtr></RltdPties>",
    );
    assert_eq!(
        direct.counterparty,
        Some(party(Some("Betaaldienst"), None, None))
    );
}

#[test]
fn a_party_of_the_holders_own_role_is_never_the_counterparty() {
    // A debit names only its debtor, who is the holder or pays for them.
    let own = "<RltdPties><Dbtr><Nm>Wij</Nm></Dbtr><DbtrAcct><Id><IBAN>NL61LUNA0000000004</IBAN>\
               </Id></DbtrAcct><UltmtDbtr><Nm>Onze afdeling</Nm></UltmtDbtr></RltdPties>\
               <RltdAgts><DbtrAgt><FinInstnId><BICFI>LUNANL2A</BICFI></FinInstnId></DbtrAgt>\
               </RltdAgts>";
    assert_eq!(detailed(own).counterparty, None);
    let credit = one(
        "<Amt Ccy=\"EUR\">1</Amt><CdtDbtInd>CRDT</CdtDbtInd><ValDt><Dt>2026-04-02</Dt></ValDt>\
         <NtryDtls><TxDtls><RltdPties><Cdtr><Nm>Wij</Nm></Cdtr><UltmtCdtr><Nm>Onze afdeling</Nm>\
         </UltmtCdtr></RltdPties></TxDtls></NtryDtls>",
    );
    assert_eq!(credit.counterparty, None);
    // What the far side states is kept, beside a named party of our own.
    let account_only = detailed(
        "<RltdPties><Dbtr><Nm>Wij</Nm></Dbtr>\
         <CdtrAcct><Id><IBAN>NL61LUNA0000000004</IBAN></Id></CdtrAcct></RltdPties>",
    );
    assert_eq!(
        account_only.counterparty,
        Some(party(None, Some("NL61LUNA0000000004"), None))
    );
}

fn batch(amount: &str, details: &str) -> String {
    format!(
        "<Amt Ccy=\"EUR\">{amount}</Amt><CdtDbtInd>DBIT</CdtDbtInd>\
         <BookgDt><Dt>2026-04-03</Dt></BookgDt><AcctSvcrRef>BATCH</AcctSvcrRef>\
         <NtryDtls><Btch><MsgId>B-MSG</MsgId><PmtInfId>B-PMT</PmtInfId></Btch>{details}</NtryDtls>"
    )
}

fn transaction(amount: &str, more: &str) -> String {
    format!("<TxDtls><Amt Ccy=\"EUR\">{amount}</Amt>{more}</TxDtls>")
}

#[test]
fn a_batch_whose_transactions_add_up_is_an_entry_per_transaction() {
    let first = transaction("10.00", "<Refs><EndToEndId>A</EndToEndId></Refs>");
    let second = transaction(
        "2.50",
        "<Refs><EndToEndId>B</EndToEndId><AcctSvcrRef>TX-B</AcctSvcrRef></Refs>\
         <RltdPties><Cdtr><Nm>Bakker</Nm></Cdtr></RltdPties>",
    );
    let read = entries(&batch("12.50", &format!("{first}{second}")));
    assert_eq!(read.len(), 2);
    assert_eq!(
        (read[0].amount, read[0].direction),
        (euros(-1000), Direction::Debit)
    );
    assert_eq!(
        (read[1].amount, read[1].direction),
        (euros(-250), Direction::Debit)
    );
    assert_eq!(read[0].end_to_end_id.as_deref(), Some("A"));
    assert_eq!(read[1].end_to_end_id.as_deref(), Some("B"));
    assert_eq!(read[0].counterparty, None);
    assert_eq!(
        read[1].counterparty,
        Some(party(Some("Bakker"), None, None))
    );
    assert_eq!(read[0].bank_reference.as_deref(), Some("BATCH"));
    assert_eq!(read[1].booked, ymd(2026, 4, 3));
    assert_eq!((read[0].settled, read[1].settled), (None, None));
    let expected = [
        ("batch_message_id", "B-MSG"),
        ("batch_payment_id", "B-PMT"),
        ("message_id", "MSG-1"),
    ];
    assert_eq!(raw(&read[0]), expected);
}

#[test]
fn a_transaction_of_a_batch_may_point_its_own_way_and_state_its_amount_in_its_details() {
    let returned = "<TxDtls><AmtDtls><TxAmt><Amt Ccy=\"EUR\">2.50</Amt></TxAmt></AmtDtls>\
                    <CdtDbtInd>CRDT</CdtDbtInd></TxDtls>";
    let read = entries(&batch(
        "10.00",
        &format!("{}{returned}", transaction("12.50", "")),
    ));
    assert_eq!(read.len(), 2);
    assert_eq!(
        (read[0].amount, read[0].direction),
        (euros(-1250), Direction::Debit)
    );
    assert_eq!(
        (read[1].amount, read[1].direction),
        (euros(250), Direction::Credit)
    );
}

#[test]
fn an_instructed_amount_is_what_a_transaction_was_for_and_the_booked_one_what_it_settled_at() {
    let foreign = transaction(
        "9.00",
        "<AmtDtls><InstdAmt><Amt Ccy=\"USD\">10.00</Amt></InstdAmt></AmtDtls>",
    );
    let read = entries(&batch(
        "12.50",
        &format!("{foreign}{}", transaction("3.50", "")),
    ));
    let dollars = Money::new(-1000, Currency::new("USD").unwrap()).unwrap();
    assert_eq!(
        (read[0].amount, read[0].settled),
        (dollars, Some(euros(-900)))
    );
    assert_eq!(read[0].moved(), euros(-900));
    assert_eq!((read[1].amount, read[1].settled), (euros(-350), None));
}

#[test]
fn a_batch_that_does_not_add_up_or_does_not_say_is_booked_once_and_whole() {
    let whole = |details: &str| {
        let entry = one(&batch("12.50", details));
        assert_eq!(entry.amount, euros(-1250));
        assert_eq!(
            (entry.end_to_end_id.as_deref(), entry.counterparty.as_ref()),
            (None, None)
        );
        entry.raw.get("transactions").cloned()
    };
    let named = "<Refs><EndToEndId>A</EndToEndId></Refs>";
    let short = format!("{}{}", transaction("10.00", named), transaction("2.49", ""));
    assert_eq!(whole(&short).as_deref(), Some("2"));
    let over = format!("{}{}", transaction("10.00", named), transaction("2.51", ""));
    assert_eq!(whole(&over).as_deref(), Some("2"));
    let silent = format!(
        "{}<TxDtls>{named}</TxDtls><TxDtls/>",
        transaction("12.50", "")
    );
    assert_eq!(whole(&silent).as_deref(), Some("3"));
    let dollars = "<TxDtls><Amt Ccy=\"USD\">2.50</Amt></TxDtls>";
    assert_eq!(
        whole(&format!("{}{dollars}", transaction("10.00", ""))).as_deref(),
        Some("2")
    );
}

#[test]
fn the_transactions_of_an_entry_are_read_across_every_group_of_details() {
    let groups = format!(
        "{HEAD}<NtryDtls>{}</NtryDtls><NtryDtls>{}</NtryDtls>",
        transaction("10.00", ""),
        transaction("2.50", "")
    );
    let amounts: Vec<i64> = entries(&groups)
        .iter()
        .map(|entry| entry.amount.minor())
        .collect();
    assert_eq!(amounts, [-1000, -250]);
}

#[test]
fn a_transaction_of_a_batch_that_cannot_be_read_refuses_the_file() {
    let refused = |second: &str| {
        let details = format!("{}\n<TxDtls>\n{second}</TxDtls>", transaction("10.00", ""));
        attempt(&batch("12.50", &details)).unwrap_err()
    };
    assert_eq!(
        refused("<Amt Ccy=\"EUR\">2,50</Amt>"),
        Error::BadAmount { line: 3 }
    );
    assert_eq!(refused("<Amt>2.50</Amt>"), Error::BadCurrency { line: 3 });
    let sideways = "<Amt Ccy=\"EUR\">2.50</Amt>\n<CdtDbtInd>X</CdtDbtInd>";
    assert_eq!(refused(sideways), Error::BadDirection { line: 4 });
    let instructed = "<Amt Ccy=\"EUR\">2.50</Amt>\n<AmtDtls><InstdAmt><Amt Ccy=\"USD\">x</Amt>\
                      </InstdAmt></AmtDtls>";
    assert_eq!(refused(instructed), Error::BadAmount { line: 4 });
}
