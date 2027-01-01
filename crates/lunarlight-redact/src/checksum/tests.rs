use super::*;

/// The example of each country in SWIFT's IBAN Registry. Three of them,
/// Nicaragua's, Russia's and São Tomé's, carry check digits that do not
/// hold, so theirs are worked out again here.
const EXAMPLES: [&str; 89] = [
    "AD1200012030200359100100",
    "AE070331234567890123456",
    "AL47212110090000000235698741",
    "AT611904300234573201",
    "AZ21NABZ00000000137010001944",
    "BA391290079401028494",
    "BE68539007547034",
    "BG80BNBG96611020345678",
    "BH67BMAG00001299123456",
    "BI4210000100010000332045181",
    "BR1800360305000010009795493C1",
    "BY13NBRB3600900000002Z00AB00",
    "CH9300762011623852957",
    "CR05015202001026284066",
    "CY17002001280000001200527600",
    "CZ6508000000192000145399",
    "DE89370400440532013000",
    "DJ2100010000000154000100186",
    "DK5000400440116243",
    "DO28BAGR00000001212453611324",
    "EE382200221020145685",
    "EG380019000500000000263180002",
    "ES9121000418450200051332",
    "FI2112345600000785",
    "FK88SC123456789012",
    "FO6264600001631634",
    "FR1420041010050500013M02606",
    "GB29NWBK60161331926819",
    "GE29NB0000000101904917",
    "GI75NWBK000000007099453",
    "GL8964710001000206",
    "GR1601101250000000012300695",
    "GT82TRAJ01020000001210029690",
    "HN88CABF00000000000250005469",
    "HR1210010051863000160",
    "HU42117730161111101800000000",
    "IE29AIBK93115212345678",
    "IL620108000000099999999",
    "IQ98NBIQ850123456789012",
    "IS140159260076545510730339",
    "IT60X0542811101000000123456",
    "JO94CBJO0010000000000131000302",
    "KW81CBKU0000000000001234560101",
    "KZ86125KZT5004100100",
    "LB62099900000001001901229114",
    "LC55HEMM000100010012001200023015",
    "LI21088100002324013AA",
    "LT121000011101001000",
    "LU280019400644750000",
    "LV80BANK0000435195001",
    "LY83002048000020100120361",
    "MC5811222000010123456789030",
    "MD24AG000225100013104168",
    "ME25505000012345678951",
    "MK07250120000058984",
    "MN121234123456789123",
    "MR1300020001010000123456753",
    "MT84MALT011000012345MTLCAST001S",
    "MU17BOMM0101101030300200000MUR",
    "NI45BAPR00000013000003558124",
    "NL91ABNA0417164300",
    "NO9386011117947",
    "OM810180000001299123456",
    "PK36SCBL0000001123456702",
    "PL61109010140000071219812874",
    "PS92PALS000000000400123456702",
    "PT50000201231234567890154",
    "QA58DOHB00001234567890ABCDEFG",
    "RO49AAAA1B31007593840000",
    "RS35260005601001611379",
    "RU0304452522540817810538091310419",
    "SA0380000000608010167519",
    "SC18SSCB11010000000000001497USD",
    "SD2129010501234001",
    "SE4550000000058398257466",
    "SI56263300012039086",
    "SK3112000000198742637541",
    "SM86U0322509800000000270100",
    "SO211000001001000100141",
    "ST32000200010192194210112",
    "SV62CENR00000000000000700025",
    "TL380080012345678910157",
    "TN5910006035183598478831",
    "TR330006100519786457841326",
    "UA213223130000026007233566001",
    "VA59001123000012345678",
    "VG96VPVG0000012345678901",
    "XK051212012345678906",
    "YE15CBYE0001018861234567891234",
];

fn kept(checksum: Checksum, found: &str) -> Option<&str> {
    checksum
        .kept(found.as_bytes())
        .map(|length| &found[..length])
}

/// `iban` in groups of four, as ISO 13616 prints one.
fn printed(iban: &str) -> String {
    let characters: Vec<char> = iban.chars().collect();
    let groups: Vec<String> = characters
        .chunks(4)
        .map(|group| group.iter().collect())
        .collect();
    groups.join(" ")
}

#[test]
fn each_country_has_its_example_and_its_length() {
    assert_eq!(
        EXAMPLES.map(|example| &example[..2]),
        IBAN_LENGTHS.map(|(country, _)| country)
    );
    for (example, (_, length)) in EXAMPLES.iter().zip(IBAN_LENGTHS) {
        assert_eq!(example.len(), length, "{example}");
        assert_eq!(kept(Checksum::Iban, example), Some(*example));
        let print = printed(example);
        assert_eq!(kept(Checksum::Iban, &print), Some(print.as_str()));
    }
}

#[test]
fn an_iban_with_a_character_changed_or_two_swapped_is_none() {
    for example in EXAMPLES {
        let bytes = example.as_bytes();
        for at in 4..bytes.len() {
            let mut changed = bytes.to_vec();
            changed[at] = if bytes[at] == b'1' { b'2' } else { b'1' };
            assert_eq!(Checksum::Iban.kept(&changed), None, "{example} at {at}");
        }
        let mut swapped = bytes.to_vec();
        swapped.swap(2, 3);
        if bytes[2] != bytes[3] {
            assert_eq!(Checksum::Iban.kept(&swapped), None, "{example}");
        }
    }
}

#[test]
fn check_digits_that_are_never_given_out_are_removed_where_the_sum_holds() {
    // Each passes MOD 97-10 where `02`, `98` and `97` do, which ident reads
    // as no IBAN, and is still a value that holds to the sum.
    for (given, never) in [
        ("NL02ABNA0417164350", "NL99ABNA0417164350"),
        ("NL98ABNA0417164368", "NL01ABNA0417164368"),
        ("NL97ABNA0417164386", "NL00ABNA0417164386"),
    ] {
        assert_eq!(kept(Checksum::Iban, given), Some(given));
        assert_eq!(kept(Checksum::Iban, never), Some(never));
        assert!(lunarlight_ident::Iban::read(never).is_err(), "{never}");
    }
}

#[test]
fn what_follows_an_iban_in_groups_is_left() {
    let belgian = "BE68 5390 0754 7034";
    assert_eq!(
        kept(Checksum::Iban, &format!("{belgian} 2026")),
        Some(belgian)
    );
    assert_eq!(kept(Checksum::Iban, &format!("{belgian} ")), Some(belgian));
    let dutch = "NL91 ABNA 0417 1643 00";
    assert_eq!(kept(Checksum::Iban, &format!("{dutch} EUR")), Some(dutch));
    let electronic = "NL91ABNA0417164300";
    assert_eq!(
        kept(Checksum::Iban, &format!("{electronic} EUR")),
        Some(electronic)
    );
}

#[test]
fn only_a_whole_iban_of_its_country_in_capitals_is_one() {
    for near in [
        // Longer than its country's IBAN, and shorter.
        "NL91ABNA04171643001",
        "NL91ABNA041716430",
        // Shorter, with a sum that holds as it stands.
        "NL58ABNA041716430",
        "NL91 ABNA 0417 1643 0012",
        // Glued to what follows it.
        "BE68539007547034x",
        // A space that is not between groups of four, and two.
        "NL91 ABN A0417164300",
        "NL91  ABNA 0417 1643 00",
        // In small letters, with no check digits, and with letters for them.
        "nl91abna0417164300",
        "NLABABNA0417164300",
        "NL9IABNA0417164300",
        "NL0SABNA0417164300",
        // No country, or one with no IBANs: the RF of a creditor's reference
        // is checked by the same sum.
        "US64SVBKUS6S3300958879",
        "RF18539007547034",
        "N",
        "",
        "NL91ABNA0417164300\u{e9}",
    ] {
        assert_eq!(kept(Checksum::Iban, near), None, "{near:?}");
    }
}

#[test]
fn a_bsn_is_nine_digits_that_pass_the_eleven_test() {
    for bsn in ["111222333", "123456782", "999999990", "000000012"] {
        assert_eq!(kept(Checksum::Bsn, bsn), Some(bsn));
    }
    for near in [
        "123456789",
        "123456781",
        "000000000",
        "12345678",
        "1234567820",
        "0123456782",
        "12345678a",
        "1234.56.782",
        "",
    ] {
        assert_eq!(kept(Checksum::Bsn, near), None, "{near}");
    }
}

#[test]
fn a_checksum_is_named_as_every_language_names_it() {
    for checksum in Checksum::ALL {
        assert_eq!(Checksum::named(checksum.name()), Some(checksum));
    }
    assert_eq!(Checksum::ALL.map(Checksum::name), ["bsn", "iban"]);
    assert_eq!(Checksum::named("IBAN"), None);
    assert_eq!(Checksum::nearest("IBAN"), Some(Checksum::Iban));
    assert_eq!(Checksum::nearest("luhn"), None);
}

#[test]
fn a_name_of_no_checksum_is_refused_by_it_and_the_one_it_is_near() {
    assert_eq!(Checksum::unknown("luhn"), "there is no checksum luhn");
    assert_eq!(
        Checksum::unknown("ibn"),
        "there is no checksum ibn; the nearest is iban"
    );
}
