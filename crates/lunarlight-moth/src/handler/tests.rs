use super::*;

#[test]
fn an_answer_being_worked_out_shows_nothing_of_it() {
    let answering = Answering::new(std::future::pending());
    assert_eq!(format!("{answering:?}"), "Answering { .. }");
}
