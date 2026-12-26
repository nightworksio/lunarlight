use crate::pipeline::Limits;
use crate::testing::incoming;

#[test]
fn what_is_put_beside_a_request_is_read_from_its_extensions_the_last_of_a_type() {
    let request = incoming(&[], b"body", Limits::new());
    assert_eq!(request.extensions().get::<u8>(), None);
    let request = request.beside(1_u8).beside("kept").beside(2_u8);
    assert_eq!(request.extensions().get::<u8>(), Some(&2));
    assert_eq!(request.extensions().get::<&str>(), Some(&"kept"));
    assert_eq!(request.body(), b"body");
}
