use super::*;

fn read(content: &str) -> Narrative {
    parse(content).unwrap()
}

fn kept(narrative: &Narrative) -> Vec<(&str, &str)> {
    let words = narrative.keywords.iter();
    words.map(|(name, value)| (*name, value.as_str())).collect()
}

#[test]
fn code_words_closed_by_a_slash_state_the_counterparty_and_the_remittance() {
    let told = read(
        "/EREF/E2E-2026-0001//CNTP/NL18LUNA0000000002/LUNANL2A/Drukkerij Inktvlek/Ons Dorp//REMI/USTD//Factuur 12/",
    );
    assert_eq!(told.code, None);
    assert_eq!(told.account.as_deref(), Some("NL18LUNA0000000002"));
    assert_eq!(told.name.as_deref(), Some("Drukkerij Inktvlek"));
    assert_eq!(told.description.as_deref(), Some("Factuur 12"));
    let expected = [
        ("EREF", "E2E-2026-0001"),
        (
            "CNTP",
            "NL18LUNA0000000002/LUNANL2A/Drukkerij Inktvlek/Ons Dorp",
        ),
        ("REMI", "USTD//Factuur 12"),
        ("BIC", "LUNANL2A"),
    ];
    assert_eq!(kept(&told), expected);
}

#[test]
fn every_code_word_of_the_order_is_kept_under_its_own_name() {
    let told = read(concat!(
        "/RTRN/MS02//CREF/C-1//EREF/E-1//PREF/P-1//IREF/I-1//MARF/M-1//CSID/NL00ZZZ000000000000",
        "//CNTP////REMI/STRD/CUR/1000000000000042//PURP/OTHR//ULTC/Winkel/W-1//ULTD/Wij/D-1",
        "//EXCH/1,1//CHGS/0,50/"
    ));
    let expected = [
        ("RTRN", "MS02"),
        ("CREF", "C-1"),
        ("EREF", "E-1"),
        ("PREF", "P-1"),
        ("IREF", "I-1"),
        ("MARF", "M-1"),
        ("CSID", "NL00ZZZ000000000000"),
        ("CNTP", "/"),
        ("REMI", "STRD/CUR/1000000000000042"),
        ("PURP", "OTHR"),
        ("ULTC", "Winkel/W-1"),
        ("ULTD", "Wij/D-1"),
        ("EXCH", "1,1"),
        ("CHGS", "0,50"),
    ];
    assert_eq!(kept(&told), expected);
    assert_eq!((told.account, told.name), (None, None));
    assert_eq!(told.description.as_deref(), Some("1000000000000042"));
}

#[test]
fn an_empty_subfield_leaves_its_slash() {
    let nameless = read("/CNTP/NL18LUNA0000000002//Drukkerij Inktvlek///REMI/USTD//Factuur/");
    assert_eq!(nameless.account.as_deref(), Some("NL18LUNA0000000002"));
    assert_eq!(nameless.name.as_deref(), Some("Drukkerij Inktvlek"));
    assert_eq!(nameless.keyword("BIC"), None);
    let unnumbered = read("/CNTP//LUNANL2A/Paper Mill Ltd///REMI/USTD//Order 7/");
    assert_eq!(unnumbered.account, None);
    assert_eq!(unnumbered.keyword("BIC"), Some("LUNANL2A"));
    assert_eq!(unnumbered.name.as_deref(), Some("Paper Mill Ltd"));
    assert_eq!(unnumbered.description.as_deref(), Some("Order 7"));
}

#[test]
fn a_value_may_hold_slashes_of_its_own() {
    let told = read(
        "/EREF/K-1/000002/25//MARF/M/1//CNTP/NL18LUNA0000000002/LUNANL2A/Drukkerij///REMI/USTD//Ref: 12/34 /RFB/AB/",
    );
    assert_eq!(told.keyword("EREF"), Some("K-1/000002/25"));
    assert_eq!(told.keyword("MARF"), Some("M/1"));
    assert_eq!(told.description.as_deref(), Some("Ref: 12/34 /RFB/AB"));
    // A code word that comes earlier in the order opens nothing.
    let earlier = read("/REMI/USTD//Zie //EREF/ en //CNTP/ hierboven/");
    assert_eq!(
        kept(&earlier),
        [("REMI", "USTD//Zie //EREF/ en //CNTP/ hierboven")]
    );
}

#[test]
fn a_line_is_cut_wherever_its_width_falls() {
    let told = read(
        "/EREF/E2E-2026-0001//CNTP/NL18LUNA0000000002/LUNANL2A/Drukkerij I\nnktvlek///\nREMI/USTD//Factuur 12 van de\n maand april/",
    );
    assert_eq!(told.name.as_deref(), Some("Drukkerij Inktvlek"));
    assert_eq!(
        told.description.as_deref(),
        Some("Factuur 12 van de maand april")
    );
}

#[test]
fn a_field_cut_at_its_end_lacks_its_last_slash() {
    let told = read("/EREF/E-1//REMI/USTD//Factuur 12 van de maa");
    assert_eq!(told.description.as_deref(), Some("Factuur 12 van de maa"));
    let bare = read("/REMI/USTD/");
    assert_eq!((bare.description, bare.keywords.len()), (None, 1));
}

#[test]
fn code_words_in_running_text_follow_the_counterparty_and_their_address() {
    let told = read(concat!(
        "NL18LUNA0000000002 drukkerij inktvlek\n",
        "dorpsstraat 1 1234 ab ons dorp\n",
        "/trtp/zakelijke europese incasso/csid/nl00zzz000000000000/name/dr\n",
        "ukkerij inktvlek bv/marf/mandaat-0042/remi/factuur 12/iban/nl18lu\n",
        "na0000000002/bic/lunanl2a/eref/e2e-2026-0001"
    ));
    assert_eq!(told.code, None);
    assert_eq!(told.name.as_deref(), Some("drukkerij inktvlek bv"));
    assert_eq!(told.account.as_deref(), Some("nl18luna0000000002"));
    assert_eq!(told.description.as_deref(), Some("factuur 12"));
    let expected = [
        ("TRTP", "zakelijke europese incasso"),
        ("CSID", "nl00zzz000000000000"),
        ("NAME", "drukkerij inktvlek bv"),
        ("MARF", "mandaat-0042"),
        ("REMI", "factuur 12"),
        ("IBAN", "nl18luna0000000002"),
        ("BIC", "lunanl2a"),
        ("EREF", "e2e-2026-0001"),
    ];
    assert_eq!(kept(&told), expected);
}

#[test]
fn the_line_above_the_code_words_names_the_counterparty_they_do_not() {
    let told = read("NL18LUNA0000000002 bloos r\n/rtyp/terugboeking/rtrn/am04/remi/vrije tekst");
    assert_eq!(told.account.as_deref(), Some("NL18LUNA0000000002"));
    assert_eq!(told.name.as_deref(), Some("bloos r"));
    assert_eq!(told.keyword("RTYP"), Some("terugboeking"));
    assert_eq!(told.keyword("RTRN"), Some("am04"));
    let batch = read(
        "BATCH\n/trtp/europese incasso batch/pref/batch 7/nrtx\n/000000003/pind/gecomprimeerd",
    );
    assert_eq!((batch.account.as_ref(), batch.name.as_ref()), (None, None));
    assert_eq!(
        kept(&batch),
        [
            ("TRTP", "europese incasso batch"),
            ("PREF", "batch 7"),
            ("NRTX", "000000003"),
            ("PIND", "gecomprimeerd"),
        ]
    );
    let domestic = read("/TRTP/Correctieboekingen/BBAN/0000000042/REMI/RENTE Q3");
    assert_eq!(domestic.account.as_deref(), Some("0000000042"));
    assert_eq!(domestic.description.as_deref(), Some("RENTE Q3"));
}

#[test]
fn a_value_in_running_text_runs_to_the_next_code_word() {
    let told = read(concat!(
        "/trtp/europese incasso/iban/nl18luna0000000002/name/naam/ultd//name/de winkel/remi//inv/ 8/29/2",
        "026/eref/e2e 01/ordp//id/d-1/benm//id/c-1/addr/dorpsstraat 1/iref/i-1/isdt/2026-04-02",
        "/svcl/core/swoc/a/swod/b/sha1/abcde/name/tweede"
    ));
    assert_eq!(told.description.as_deref(), Some("/inv/ 8/29/2026"));
    assert_eq!(told.name.as_deref(), Some("naam"));
    let expected = [
        ("TRTP", "europese incasso"),
        ("IBAN", "nl18luna0000000002"),
        ("NAME", "naam"),
        ("ULTD", "de winkel"),
        ("REMI", "/inv/ 8/29/2026"),
        ("EREF", "e2e 01"),
        ("ORDP", "d-1"),
        ("BENM", "c-1"),
        ("ADDR", "dorpsstraat 1"),
        ("IREF", "i-1"),
        ("ISDT", "2026-04-02"),
        ("SVCL", "core"),
        ("SWOC", "a"),
        ("SWOD", "b"),
        ("SHA1", "abcde"),
    ];
    assert_eq!(kept(&told), expected);
    // A code word with nothing after it is kept, and states nothing.
    let empty = read("/trtp//name//remi/");
    assert_eq!(kept(&empty), [("TRTP", ""), ("NAME", ""), ("REMI", "")]);
    assert_eq!((empty.name, empty.description), (None, None));
}

#[test]
fn a_field_that_starts_no_code_words_is_in_neither_layout() {
    assert_eq!(parse("Betaalautomaat 28-04"), None);
    assert_eq!(parse("005?20EREF+REF-A?32KIOSK"), None);
    assert_eq!(parse(""), None);
    // The code words of the second layout start a line.
    assert_eq!(parse("zie /trtp/ en /remi/ in de handleiding"), None);
    assert_eq!(parse("/XREF/E-1//REMI/USTD//Factuur/"), None);
    assert_eq!(parse("/EREFE-1"), None);
    assert_eq!(parse("EREF/E-1/"), None);
}
