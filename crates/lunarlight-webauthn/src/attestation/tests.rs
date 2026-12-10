use super::*;
use crate::testing::{NONE, SELF, hex};

#[test]
fn an_attestation_object_is_its_format_statement_and_data() {
    let none = AttestationObject::read(&hex(NONE.attestation_object)).unwrap();
    assert_eq!(
        (none.format.as_str(), &none.statement[..]),
        ("none", &[0xa0][..])
    );
    assert_eq!(none.auth_data.len(), 164);
    let packed = AttestationObject::read(&hex(SELF.attestation_object)).unwrap();
    assert_eq!(packed.format, "packed");
    assert_eq!(&packed.statement[..1], [0xa2]);
    assert_eq!(
        AttestationObject::read(&[0xa0]).unwrap_err().reason(),
        Kind::AttestationObject
    );
    assert_eq!(
        AttestationObject::read(&[0x80]).unwrap_err().reason(),
        Kind::AttestationObject
    );
}
