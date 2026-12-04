//! What a total and its details become, what the trailer has to state, and
//! the order the records of a statement come in.

use super::*;

/// A movement of sequence `0001` whose transaction code opens with `kind`.
fn typed(detail: &str, kind: &str, amount: &str, text: &str) -> String {
    let fields = [(54, kind), (63, text)];
    movement("0001", detail, "1", amount, &fields)
}

/// What each entry of the one statement in `movements` states: its amount,
/// its detail number and how many records are parts of it.
fn booked(movements: &[String]) -> Vec<(i64, String, Option<String>)> {
    let statement = one(&around(movements));
    let told = statement.entries.iter().map(|entry| {
        let noted = |name: &str| entry.raw.get(name).cloned();
        (
            entry.amount.minor(),
            noted("detail").unwrap_or_default(),
            noted("details"),
        )
    });
    told.collect()
}

fn entry(minor: i64, detail: &str, details: Option<&str>) -> (i64, String, Option<String>) {
    (minor, detail.to_owned(), details.map(str::to_owned))
}

#[test]
fn a_total_of_the_customer_is_an_entry_for_each_transaction_it_gathers() {
    let statement = one(&around(&[
        typed("0000", "1", "000000000012500", "Verzamelopdracht"),
        typed("0001", "5", "000000000010000", "Factuur 101"),
        record(&[(1, "23"), (3, "00010001"), (48, "Drukkerij Inktvlek")]),
        typed("0002", "5", "000000000002500", "Factuur 102"),
        movement("0002", "0000", "0", "000000000000100", &[]),
    ]));
    let told: Vec<(i64, Option<&str>, Option<&str>)> = statement
        .entries
        .iter()
        .map(|entry| {
            (
                entry.amount.minor(),
                entry.remittance.as_deref(),
                entry.raw.get("detail").map(String::as_str),
            )
        })
        .collect();
    let expected = [
        (-1000, Some("Factuur 101"), Some("0001")),
        (-250, Some("Factuur 102"), Some("0002")),
        (10, None, Some("0000")),
    ];
    assert_eq!(told, expected);
    let named = statement.entries[0]
        .counterparty
        .as_ref()
        .and_then(|other| other.name.as_deref());
    assert_eq!(named, Some("Drukkerij Inktvlek"));
    assert_eq!(statement.entries[0].raw.get("details"), None);
}

#[test]
fn a_total_of_the_bank_is_an_entry_for_each_transaction_and_none_for_its_details() {
    let read = booked(&[
        typed("0000", "2", "000000000012500", ""),
        typed("0001", "6", "000000000010000", ""),
        typed("0002", "7", "000000000002500", ""),
        typed("0003", "9", "000000000002000", ""),
        typed("0004", "9", "000000000000500", ""),
    ]);
    assert_eq!(
        read,
        [entry(-1000, "0001", None), entry(-250, "0002", Some("2"))]
    );
}

#[test]
fn a_total_its_transactions_do_not_add_up_to_is_booked_once_and_whole() {
    let read = booked(&[
        typed("0000", "1", "000000000012500", ""),
        typed("0001", "5", "000000000010000", ""),
        typed("0002", "5", "000000000002490", ""),
    ]);
    assert_eq!(read, [entry(-1250, "0000", Some("2"))]);
}

#[test]
fn an_amount_the_bank_breaks_down_is_one_entry() {
    let costs = booked(&[
        typed("0000", "3", "000000000012500", ""),
        typed("0001", "8", "000000000010000", ""),
        typed("0002", "8", "000000000002500", ""),
    ]);
    assert_eq!(costs, [entry(-1250, "0000", Some("2"))]);
    // A simple amount has no transactions under it, whatever follows.
    let simple = booked(&[
        typed("0000", "0", "000000000010000", ""),
        typed("0001", "5", "000000000010000", ""),
    ]);
    assert_eq!(simple, [entry(-1000, "0000", Some("1"))]);
}

#[test]
fn a_total_with_nothing_after_it_is_itself_the_entry() {
    for kind in ["1", "2"] {
        let alone = booked(&[typed("0000", kind, "000000000012500", "")]);
        assert_eq!(alone, [entry(-1250, "0000", None)], "{kind}");
        let nothing = booked(&[typed("0000", kind, "000000000000000", "")]);
        assert_eq!(nothing, [entry(0, "0000", None)], "{kind}");
    }
}

#[test]
fn a_total_followed_by_records_that_are_not_its_transactions_is_booked_whole() {
    let after = |total: &str, kinds: &[&str]| {
        let mut movements = vec![typed("0000", total, "000000000010000", "")];
        for (index, kind) in kinds.iter().enumerate() {
            let detail = format!("{:04}", index + 1);
            let amount = if index == 0 {
                "000000000010000"
            } else {
                "000000000000000"
            };
            movements.push(typed(&detail, kind, amount, ""));
        }
        booked(&movements)
    };
    let whole = |count: &str| vec![entry(-1000, "0000", Some(count))];
    // A `6` is a transaction of the bank's total, not of the customer's.
    assert_eq!(after("1", &["6"]), whole("1"));
    assert_eq!(after("2", &["5"]), whole("1"));
    // A `9` details a `7`, and nothing else.
    assert_eq!(after("2", &["9"]), whole("1"));
    assert_eq!(after("2", &["6", "9"]), whole("2"));
    assert_eq!(after("1", &["5", "9"]), whole("2"));
    assert_eq!(after("2", &["7", "8"]), whole("2"));
    assert_eq!(after("2", &["7", "9"]), [entry(-1000, "0001", Some("1"))]);
}

#[test]
fn a_detail_without_the_movement_it_is_a_detail_of_is_refused() {
    let alone = typed("0001", "6", "000000000010000", "");
    assert_eq!(
        attempt(&around(&[alone])),
        Err(Error::Malformed { line: 3 })
    );
    let other = movement("0002", "0001", "1", "000000000010000", &[(54, "5")]);
    let read = attempt(&around(&[typed("0000", "1", "000000000010000", ""), other]));
    assert_eq!(read, Err(Error::Malformed { line: 4 }));
}

/// A statement of one debit, one credit with a detail, a part, an
/// information record and both balances, under `trailer`.
fn under(trailer: String) -> Result<Vec<Statement>, Error> {
    attempt(&[
        header(),
        old("0", "000000001000000", "010426"),
        movement("0001", "0000", "1", "000000000012500", &[]),
        part("23", &[(48, "Bakker")]),
        part("31", &[(41, "Brood")]),
        movement("0002", "0000", "0", "000000000250000", &[(54, "3")]),
        movement("0002", "0001", "0", "000000000250000", &[(54, "8")]),
        new("0", "000000001237500", "050426"),
        record(&[(1, "4"), (33, "Vrije mededeling")]),
        trailer,
    ])
}

#[test]
fn a_trailer_counts_the_records_and_sums_the_movements_without_their_details() {
    let read = under(trailer("000007", "000000000012500", "000000000250000")).unwrap();
    assert_eq!(read[0].check(), Ok(crate::Verdict::Balanced));
}

#[test]
fn a_statement_that_disagrees_with_its_trailer_is_refused() {
    let wrong = Err(Error::BadTotal { line: 10 });
    assert_eq!(
        under(trailer("000008", "000000000012500", "000000000250000")),
        wrong
    );
    assert_eq!(
        under(trailer("000007", "000000000012490", "000000000250000")),
        wrong
    );
    // The detail of the credit is no movement of its own.
    assert_eq!(
        under(trailer("000007", "000000000012500", "000000000500000")),
        wrong
    );
    assert_eq!(
        under(trailer("000007", "000000000250000", "000000000012500")),
        wrong
    );
}

#[test]
fn a_trailer_that_states_no_totals_is_refused() {
    let unshaped = Err(Error::Malformed { line: 10 });
    assert_eq!(
        under(trailer("      ", "000000000012500", "000000000250000")),
        unshaped
    );
    assert_eq!(
        under(trailer("+00007", "000000000012500", "000000000250000")),
        unshaped
    );
    let unread = Err(Error::BadAmount { line: 10 });
    assert_eq!(
        under(trailer("000007", "               ", "000000000250000")),
        unread
    );
    assert_eq!(
        under(trailer("000007", "000000000012500", "00000000025000x")),
        unread
    );
}

#[test]
fn a_statement_without_its_trailer_is_refused() {
    let opened = [header(), old("0", "000000001000000", "010426")];
    assert_eq!(attempt(&opened), Err(Error::Malformed { line: 2 }));
    assert_eq!(attempt(&[header()]), Err(Error::Malformed { line: 1 }));
    let mut cut = opened.to_vec();
    cut.push(header());
    assert_eq!(attempt(&cut), Err(Error::Malformed { line: 3 }));
    assert_eq!(
        attempt(&[header(), header()]),
        Err(Error::Malformed { line: 2 })
    );
}

#[test]
fn a_record_out_of_its_place_is_refused() {
    let balance = old("0", "000000001000000", "010426");
    let twice = attempt(&[header(), balance.clone(), balance.clone()]);
    assert_eq!(twice, Err(Error::Malformed { line: 3 }));
    let mut headless = around(&[]);
    headless.push(balance);
    assert_eq!(attempt(&headless), Err(Error::Malformed { line: 4 }));
    let mut older = around(&[]);
    older.push(format!("{}1", header().split_at(127).0));
    assert_eq!(attempt(&older), Err(Error::Malformed { line: 4 }));
}

#[test]
fn a_record_the_standard_does_not_have_is_refused() {
    for unknown in ["5", "7", "X", "24", "20", "34", "30"] {
        let read = attempt(&around(&[
            movement("0001", "0000", "0", "000000000012340", &[]),
            record(&[(1, unknown), (3, "00010000")]),
        ]));
        assert_eq!(read, Err(Error::Malformed { line: 4 }), "{unknown}");
    }
}
