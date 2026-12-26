use crate::pipeline::Limits;
use crate::refusal::Refusal;
use crate::testing::incoming;
use crate::wiring::Need;

#[test]
fn what_is_put_beside_a_request_is_read_from_its_extensions_the_last_of_a_type() {
    let request = incoming(&[], b"body", Limits::new());
    assert_eq!(request.extensions().get::<u8>(), None);
    let request = request.beside(1_u8).beside("kept").beside(2_u8);
    assert_eq!(request.extensions().get::<u8>(), Some(&2));
    assert_eq!(request.extensions().get::<&str>(), Some(&"kept"));
    assert_eq!(request.body(), b"body");
}

#[test]
fn what_is_given_is_taken_and_what_is_not_is_refused_by_the_need_of_it() {
    let need = || Need::given::<u8>("a number", "`App::numbered`");
    let request = incoming(&[], b"", Limits::new()).beside(7_u8);
    assert!(matches!(request.given::<u8>(need), Ok(7)));
    let refused = request.given::<u16>(need);
    assert!(matches!(refused, Err(Refusal::Unwired { need: named }) if named == need()));
}
