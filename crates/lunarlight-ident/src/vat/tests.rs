use super::*;

/// What reading `text` answers: its normal form, or the kind refused.
fn read(text: &str) -> Result<String, Kind> {
    Vat::read(text)
        .map(|vat| vat.to_string())
        .map_err(|error| error.reason())
}

#[test]
fn a_number_of_every_country_is_read_by_its_own_check() {
    // Each is an example its tax administration or the European
    // Commission gives, as python-stdnum collects them, or one worked out
    // to reach a branch of a check.
    let numbers = [
        "ATU13585627",
        "BE0403019261",
        "BE0428759497",
        "BG175074752",
        "BG7523169263",
        "BG7111042925",
        "BG1000000007",
        "CY10259033P",
        "CZ25123891",
        "CZ7103192745",
        "CZ7153190000",
        "CZ0402290009",
        "CZ640903926",
        "CZ401231123",
        "DE136695976",
        "DK13585628",
        "EE100594102",
        "EL094259216",
        "ESB64717838",
        "ESQ2826000H",
        "ES54362315K",
        "ESX5253868R",
        "ESM1234567L",
        "FI20774740",
        "FR40303265045",
        "FR23334175221",
        "FRK7399859412",
        "FR4Z123456782",
        "FR34000123456",
        "HR33392005961",
        "HU12892312",
        "IE6433435F",
        "IE6433435OA",
        "IE8D79739I",
        "IE8+79739I",
        "IE8*79739I",
        "IT00743110157",
        "IT12345671205",
        "LT119511515",
        "LT100001919017",
        "LT100004801610",
        "LU15027442",
        "LV40003521600",
        "LV16117519997",
        "LV32867300679",
        "MT11679112",
        "NL004495445B01",
        "NL002455799B11",
        "NL000099998B57",
        "PL8567346215",
        "PT501964843",
        "RO18547290",
        "SE123456789701",
        "SI50223054",
        "SK2022749619",
        "SK7103192745",
        "XI980780684",
        "XI980780684001",
        "XI100000047",
        "XI100000089",
        "XI010000090",
        "XIGD123",
        "XIHA500",
    ];
    for number in numbers {
        assert_eq!(read(number).as_deref(), Ok(number), "{number}");
    }
    let countries: Vec<&str> = numbers.iter().map(|number| &number[..2]).collect();
    for country in Country::ALL {
        assert!(countries.contains(&country.prefix()), "{country}");
    }
}

#[test]
fn a_mistyped_digit_is_refused_by_the_check_of_every_country() {
    for number in [
        "ATU13585626",
        "BE0431150351",
        "BG175074751",
        "BG1000000008",
        "CY10259033Z",
        "CZ25123890",
        "CZ7103192746",
        "CZ640903927",
        "DE136695978",
        "DK13585627",
        "EE100594103",
        "EL123456781",
        "ESB64717839",
        "ESQ2826000J",
        "ES54362315A",
        "ESX5253868S",
        "ESM1234567K",
        "FI20774741",
        "FR84323140391",
        "FR40303265046",
        "FRK7399859413",
        "FR35000123456",
        "HR33392005962",
        "HU12892313",
        "IE6433435E",
        "IE6433435OB",
        "IE8D79739J",
        "IT00743110158",
        "LT100001919018",
        "LT119511516",
        "LU15027443",
        "LV40003521601",
        "LV32867300677",
        "MT11679113",
        "NL123456789B01",
        "NL123456789B90",
        "PL8567346216",
        "PT501964842",
        "RO18547291",
        "SE123456789101",
        "SI50223055",
        "SK2022749618",
        "XI802311781",
        "XI010000035",
    ] {
        assert_eq!(read(number), Err(Kind::Check), "{number}");
    }
}

#[test]
fn a_belgian_check_is_97_less_the_rest_and_never_00_98_or_99() {
    // 00000097 leaves nothing modulo 97, so its check is 97; 00, which
    // makes the same sum, is none. 00000096 leaves 96, so its check is 1;
    // 98 makes the same sum, and is none either.
    assert_eq!(read("BE0000009797").as_deref(), Ok("BE0000009797"));
    assert_eq!(read("BE0000009601").as_deref(), Ok("BE0000009601"));
    for number in ["BE0000009700", "BE0000009698", "BE0000009599"] {
        assert_eq!(read(number), Err(Kind::Check), "{number}");
    }
}

#[test]
fn a_birth_number_whose_rest_leaves_10_ends_in_0_only_before_1985() {
    // 841231005 and 040101005 each leave 10 modulo 11, which no digit
    // checks: born on 31 December 1984 the number ends in 0, and born from
    // 1985 on no such number is given out.
    assert_eq!(read("CZ8412310050").as_deref(), Ok("CZ8412310050"));
    assert_eq!(read("SK8412310050").as_deref(), Ok("SK8412310050"));
    for number in ["CZ8501011300", "CZ0401010050"] {
        assert_eq!(read(number), Err(Kind::Check), "{number}");
    }
}

#[test]
fn a_dutch_number_holds_to_either_of_its_two_checks() {
    // The 11-test of an RSIN or a citizen service number, given out before
    // 2020: 123456782 is the example the government gives of one.
    assert_eq!(read("NL123456782B01").as_deref(), Ok("NL123456782B01"));
    assert_eq!(read("NL004495445B01").as_deref(), Ok("NL004495445B01"));
    // MOD 97-10 over the whole, as a sole trader's number since 2020 has:
    // NL000099998B57 is the Belastingdienst's own example.
    assert_eq!(read("NL000099998B57").as_deref(), Ok("NL000099998B57"));
    assert_eq!(read("NL002455799B11").as_deref(), Ok("NL002455799B11"));
    // One that holds to both, and one to neither.
    assert_eq!(read("NL000000590B01").as_deref(), Ok("NL000000590B01"));
    assert_eq!(read("NL000099998B58"), Err(Kind::Check));
    // The branch is part of the second check, and not of the first.
    assert_eq!(read("NL123456782B02").as_deref(), Ok("NL123456782B02"));
    assert_eq!(read("NL000099998B56"), Err(Kind::Check));
    for (number, kind) in [
        ("NL000000000B01", Kind::Unissued),
        ("NL123456782B00", Kind::Unissued),
        ("NL123456782A01", Kind::Form),
        ("NL12345678B01", Kind::Length),
        ("NL123456782", Kind::Length),
        ("NL12345678B201", Kind::Form),
    ] {
        assert_eq!(read(number), Err(kind), "{number}");
    }
}

#[test]
fn greece_is_el_in_a_vat_number_and_gr_is_read_as_it() {
    assert_eq!(read("EL094259216").as_deref(), Ok("EL094259216"));
    assert_eq!(read("GR094259216").as_deref(), Ok("EL094259216"));
    assert_eq!(read("gr 94259216").as_deref(), Ok("EL094259216"));
    assert_eq!(Country::Greece.prefix(), "EL");
    assert_eq!(Country::Greece.iso(), "GR");
    assert_eq!(Country::of_iso("GR"), Some(Country::Greece));
    assert_eq!(Country::of_iso("gr"), Some(Country::Greece));
    assert_eq!(Country::of_iso("EL"), None);
    assert_eq!(Country::of_prefix("EL"), Some(Country::Greece));
    assert_eq!(Country::of_prefix("GR"), None);
    let greek = Vat::read_in(Country::Greece, "GR 094 259 216").unwrap();
    assert_eq!(greek.as_str(), "EL094259216");
    assert_eq!(Vat::read_in(Country::Greece, "094259216").unwrap(), greek);
    assert_eq!(Vat::read_in(Country::Greece, "EL094259216").unwrap(), greek);
}

#[test]
fn northern_ireland_is_xi_and_no_address_names_it() {
    assert_eq!(Country::NorthernIreland.prefix(), "XI");
    assert_eq!(Country::NorthernIreland.iso(), "GB");
    assert_eq!(Country::of_iso("GB"), None);
    assert_eq!(Country::of_iso("XI"), None);
    assert_eq!(Country::of_prefix("xi"), Some(Country::NorthernIreland));
    assert_eq!(read("GB980780684"), Err(Kind::Country));
}

#[test]
fn a_number_is_written_as_vies_takes_it() {
    let vat = Vat::read(" nl 0044.95445-b01 ").unwrap();
    assert_eq!(vat.as_str(), "NL004495445B01");
    assert_eq!(vat.number(), "004495445B01");
    assert_eq!(vat.country(), Country::Netherlands);
    // A Belgian number of nine digits, and a Greek one of eight, gain the
    // zero their states put in front of them.
    assert_eq!(read("BE403019261").as_deref(), Ok("BE0403019261"));
    assert_eq!(read("BE 403.019.261").as_deref(), Ok("BE0403019261"));
    assert_eq!(read("EL94259216").as_deref(), Ok("EL094259216"));
    assert_eq!(read("CY-10259033P ").as_deref(), Ok("CY10259033P"));
    assert_eq!(read("es x-5253868-r").as_deref(), Ok("ESX5253868R"));
}

#[test]
fn a_number_read_in_its_country_may_leave_its_prefix_out() {
    let dutch = Vat::read_in(Country::Netherlands, "004495445B01").unwrap();
    assert_eq!(dutch.as_str(), "NL004495445B01");
    assert_eq!(
        Vat::read_in(Country::Netherlands, "NL004495445B01").unwrap(),
        dutch
    );
    assert_eq!(
        Vat::read_in(Country::Belgium, "403019261")
            .unwrap()
            .as_str(),
        "BE0403019261"
    );
    // A number of another country is no number of this one.
    let other = Vat::read_in(Country::Belgium, "NL004495445B01").unwrap_err();
    assert_eq!(other.reason(), Kind::Length);
    assert_eq!(
        Vat::read_in(Country::Germany, "NL136695976")
            .unwrap_err()
            .reason(),
        Kind::Length
    );
    assert_eq!(
        Vat::read_in(Country::Germany, "").unwrap_err().reason(),
        Kind::Empty
    );
}

#[test]
fn a_french_number_whose_key_is_fr_is_read_whole_without_its_prefix() {
    // FR is a key of two letters, which 732829338 takes: read as the
    // prefix, it leaves nine digits, which are no French number.
    let read_in = |text| Vat::read_in(Country::France, text).map(|vat| vat.to_string());
    assert_eq!(read_in("FR732829338").as_deref(), Ok("FRFR732829338"));
    assert_eq!(read_in("FRFR732829338").as_deref(), Ok("FRFR732829338"));
    assert_eq!(read("FRFR732829338").as_deref(), Ok("FRFR732829338"));
    // Where neither reading is a number, the one without the prefix says
    // why: eleven digits that fail their check, not thirteen characters.
    assert_eq!(
        read_in("FR12345678901").map_err(|error| error.reason()),
        Err(Kind::Check)
    );
}

#[test]
fn a_part_never_given_out_and_a_wrong_form_are_named_as_such() {
    for (number, kind) in [
        ("", Kind::Empty),
        ("N", Kind::Length),
        ("NL", Kind::Length),
        ("US123456789", Kind::Country),
        ("123456789", Kind::Country),
        ("NL004495445B01!", Kind::Character),
        ("NLÖ04495445B01", Kind::Character),
        ("AT13585627", Kind::Length),
        ("ATX13585627", Kind::Form),
        ("ATU1358562A", Kind::Form),
        ("BE2403019261", Kind::Unissued),
        ("BE0000000000", Kind::Unissued),
        ("EE000000000", Kind::Unissued),
        ("EL000000000", Kind::Unissued),
        ("FI00000000", Kind::Unissued),
        ("HU00000000", Kind::Unissued),
        ("LU00000000", Kind::Unissued),
        ("PL0000000000", Kind::Unissued),
        ("SE000000000001", Kind::Unissued),
        ("XI000000000", Kind::Unissued),
        ("XI000000000123", Kind::Unissued),
        ("BE040301926A", Kind::Form),
        ("BG17507475", Kind::Length),
        ("CY12000000X", Kind::Unissued),
        ("CY102590331", Kind::Form),
        ("CY1025903P", Kind::Length),
        ("CZ91234567", Kind::Unissued),
        ("CZ541231123", Kind::Unissued),
        ("CZ7113192745", Kind::Unissued),
        ("CZ1234567", Kind::Length),
        ("DE036695976", Kind::Unissued),
        ("DK03585628", Kind::Unissued),
        ("ESI1234567A", Kind::Form),
        ("ESB6471783", Kind::Length),
        ("ESBB4717838", Kind::Form),
        ("FRIO334175221", Kind::Form),
        ("FR40303265O45", Kind::Form),
        ("IE6433435", Kind::Length),
        ("IE6433435X", Kind::Form),
        ("IEA433435F", Kind::Form),
        ("IE8?79739I", Kind::Character),
        ("IT00000000018", Kind::Unissued),
        ("IT12345671015", Kind::Unissued),
        ("LT119511525", Kind::Unissued),
        ("LT100001919027", Kind::Unissued),
        ("LV16137519997", Kind::Unissued),
        ("MT01679112", Kind::Unissued),
        ("NL+04495445B01", Kind::Form),
        ("PT001964843", Kind::Unissued),
        ("RO018547290", Kind::Unissued),
        ("RO1", Kind::Length),
        ("RO12345678901", Kind::Length),
        ("SE123456789702", Kind::Unissued),
        ("SI00223054", Kind::Unissued),
        ("SK0012749619", Kind::Unissued),
        ("SK2012749619", Kind::Unissued),
        ("XIGD500", Kind::Unissued),
        ("XIHA499", Kind::Unissued),
        ("XIAB123", Kind::Form),
        ("XI1234567", Kind::Length),
        ("XI98078068A", Kind::Form),
    ] {
        assert_eq!(read(number), Err(kind), "{number}");
    }
}

#[test]
fn every_country_has_its_own_prefix_and_iso_code() {
    let prefixes: Vec<&str> = Country::ALL
        .iter()
        .map(|country| country.prefix())
        .collect();
    let mut sorted = prefixes.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        sorted, prefixes,
        "in the order of their prefixes, each once"
    );
    for country in Country::ALL {
        assert_eq!(Country::of_prefix(country.prefix()), Some(country));
        assert_eq!(country.to_string(), country.prefix());
        let differs = matches!(country, Country::Greece | Country::NorthernIreland);
        assert_eq!(country.iso() != country.prefix(), differs, "{country}");
        if country != Country::NorthernIreland {
            assert_eq!(Country::of_iso(country.iso()), Some(country));
        }
    }
    assert_eq!(Country::of_prefix("US"), None);
    assert_eq!(Country::of_prefix("N"), None);
}
