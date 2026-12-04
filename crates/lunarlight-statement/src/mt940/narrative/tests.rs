use super::*;

fn keyword<'a>(narrative: &'a Narrative, name: &str) -> Option<&'a str> {
    narrative.keyword(name)
}

#[test]
fn a_structured_narrative_states_its_code_counterparty_and_reference() {
    let read = parse("005?00DD?20EREF+FACTUUR-2026-04?32GROENTEBOER DE KROP?31NL45LUNA0000000001");
    assert_eq!(read.code.as_deref(), Some("005"));
    assert_eq!(keyword(&read, "EREF"), Some("FACTUUR-2026-04"));
    assert_eq!(read.name.as_deref(), Some("GROENTEBOER DE KROP"));
    assert_eq!(read.account.as_deref(), Some("NL45LUNA0000000001"));
    assert_eq!(read.description, None);
}

#[test]
fn the_two_name_subfields_are_one_name() {
    let read = parse("100?32FIETSENMAKER DE SNELLE ?33BAND UTRECHT?31NL18LUNA0000000002");
    assert_eq!(
        read.name.as_deref(),
        Some("FIETSENMAKER DE SNELLE BAND UTRECHT")
    );
}

#[test]
fn every_keyword_that_follows_a_plus_has_its_own_value() {
    let read = parse(concat!(
        "005?20EREF+REF-A+MREF+MAND-B+CRED+CRED-C+SVWZ+Abonnement april+KREF+KREF-D+PURP+OTHR",
        "?21BIC LUNANL2A+IBAN+NL00LUNA+ABWA+Iemand+MDAT+2026+COAM+1,00+OAMT+2,00?32KIOSK"
    ));
    assert_eq!(keyword(&read, "EREF"), Some("REF-A"));
    assert_eq!(keyword(&read, "MREF"), Some("MAND-B"));
    assert_eq!(keyword(&read, "CRED"), Some("CRED-C"));
    assert_eq!(keyword(&read, "SVWZ"), Some("Abonnement april"));
    assert_eq!(keyword(&read, "KREF"), Some("KREF-D"));
    assert_eq!(keyword(&read, "PURP"), Some("OTHR"));
    assert_eq!(keyword(&read, "BIC"), Some("LUNANL2A"));
    assert_eq!(keyword(&read, "IBAN"), Some("NL00LUNA"));
    assert_eq!(keyword(&read, "ABWA"), Some("Iemand"));
    assert_eq!(keyword(&read, "MDAT"), Some("2026"));
    assert_eq!(keyword(&read, "COAM"), Some("1,00"));
    assert_eq!(keyword(&read, "OAMT"), Some("2,00"));
    assert_eq!(keyword(&read, "NOPE"), None);
    assert_eq!(read.description.as_deref(), Some("Abonnement april"));
    assert_eq!(read.account.as_deref(), Some("NL00LUNA"));
    let names: Vec<&str> = read.keywords.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "EREF", "MREF", "CRED", "SVWZ", "KREF", "PURP", "IBAN", "ABWA", "MDAT", "COAM", "OAMT",
            "BIC"
        ]
    );
}

#[test]
fn a_keyword_after_a_space_stays_in_the_value_before_it() {
    let read = parse("005?20SVWZ+Europese incasso: factuur 7 EREF?21+REF-7?31NL45LUNA0000000001");
    assert_eq!(
        keyword(&read, "SVWZ"),
        Some("Europese incasso: factuur 7 EREF+REF-7")
    );
    assert_eq!(keyword(&read, "EREF"), None);
    assert_eq!(
        read.description.as_deref(),
        Some("Europese incasso: factuur 7 EREF+REF-7")
    );
}

#[test]
fn the_account_subfield_wins_over_the_iban_keyword() {
    let read = parse("100?20IBAN+NL00KEYWORD?31NL45LUNA0000000001");
    assert_eq!(read.account.as_deref(), Some("NL45LUNA0000000001"));
    let blank = parse("100?20IBAN+NL00KEYWORD?31   ");
    assert_eq!(blank.account.as_deref(), Some("NL00KEYWORD"));
}

#[test]
fn a_keyword_written_twice_keeps_its_last_value_and_an_empty_one_is_none() {
    let read = parse("100?20EREF+one+EREF+two+MREF++KREF+k");
    assert_eq!(keyword(&read, "EREF"), Some("two"));
    assert_eq!(keyword(&read, "MREF"), None);
    assert_eq!(keyword(&read, "KREF"), Some("k"));
    let emptied = parse("100?20EREF+one+EREF+");
    assert_eq!(keyword(&emptied, "EREF"), None);
}

#[test]
fn the_bic_is_the_first_one_with_anything_after_it() {
    assert_eq!(
        keyword(&parse("100?20EREF+A BIC LUNANL2A"), "EREF"),
        Some("A ")
    );
    assert_eq!(
        keyword(&parse("100?20EREF+A BIC LUNANL2A"), "BIC"),
        Some("LUNANL2A")
    );
    assert_eq!(keyword(&parse("100?20BIC ONE BIC TWO"), "BIC"), Some("ONE"));
    assert_eq!(keyword(&parse("100?20BIC   BIC TWO"), "BIC"), None);
    assert_eq!(keyword(&parse("100?20text BIC "), "BIC"), None);
    assert_eq!(keyword(&parse("100?20BIC É+EREF+x"), "BIC"), Some("É"));
    assert_eq!(keyword(&parse("100?20BIC +EREF+x"), "BIC"), Some("+EREF+x"));
}

#[test]
fn a_purpose_without_svwz_is_described_by_what_is_left_of_it() {
    assert_eq!(
        parse("100?20Huur  maart EREF+R-1+MREF+M-1?21 tweede   regel")
            .description
            .as_deref(),
        Some("Huur maart +")
    );
    assert_eq!(
        parse("100?20Huur BIC LUNANL2A+x").description.as_deref(),
        Some("Huur +x")
    );
    assert_eq!(
        parse("100?20Huur BIC +x BIC ").description.as_deref(),
        Some("Huur BIC +x BIC")
    );
    assert_eq!(parse("100?20EREF+R-1").description, None);
    assert_eq!(parse("100?20SVWZ+   ?21").description, None);
    assert_eq!(parse("100?32NAAM").description, None);
}

#[test]
fn a_narrative_without_a_code_and_subfields_is_free_text() {
    let read = parse("  Vrije tekst zonder subvelden.\ntweede regel  ");
    assert_eq!(read.code, None);
    assert_eq!(
        read.description.as_deref(),
        Some("Vrije tekst zonder subvelden.\ntweede regel")
    );
    assert_eq!((read.name, read.account), (None, None));
    assert_eq!(read.keywords.len(), 0);
    assert_eq!(parse("005 no subfields").code, None);
    assert_eq!(parse("AB5?20x").code, None);
    assert_eq!(parse("é?").code, None);
    assert_eq!(parse("  ").description, None);
}

#[test]
fn subfields_are_read_across_line_breaks() {
    let read = parse("005?20EREF+FACTUUR-20\r\n26-04\n?32KIOSK OP DE HOEK?31NL45LUNA0000000001");
    assert_eq!(keyword(&read, "EREF"), Some("FACTUUR-2026-04"));
    assert_eq!(read.name.as_deref(), Some("KIOSK OP DE HOEK"));
}

#[test]
fn a_question_mark_that_opens_no_subfield_drops_what_follows_it() {
    let read = parse("100?20Wat is dit?nu?21 verder?3?é9x?32NAAM");
    assert_eq!(read.description.as_deref(), Some("Wat is dit verder"));
    assert_eq!(read.name.as_deref(), Some("NAAM"));
}

#[test]
fn a_subfield_written_in_two_parts_is_joined() {
    let read = parse("100?32Eerste ?20doel?32helft");
    assert_eq!(read.name.as_deref(), Some("Eerste helft"));
    assert_eq!(read.description.as_deref(), Some("doel"));
}
