//! An authority named as the root that Google's factories certify under, with
//! a key of its own: no issue of that root, though it bears its name.

use super::*;
use crate::testing::{now, run, verifier};

/// A root of the name the factories' root has, which holds to 2049.
const NAMED: &str = "308201073081baa003020102020101300506032b6570301b311930170603550405131066393230303965383533623662303435301e170d3136303532363030303030305a170d3439303130313030303030305a301b311930170603550405131066393230303965383533623662303435302a300506032b65700321003b6ebf2dc8a8ba7e110cba1502a34ad59e2702e9c89c88a96f1299c741796b4fa3233021300f0603551d130101ff040530030101ff300e0603551d0f0101ff040403020204300506032b6570034100d919e7a4b577b3f0ed3d6aa61d1bd858b624dc5167136800457e0a80d01d8dc86c10810f6ed95be2cf363c6753edb4836506395bcc25814b8697958f3452af05";

/// The authority of the same name and another key, which that root signed, and
/// which ended in May 2026.
const AUTHORITY: &str = "308201073081baa003020102020102300506032b6570301b311930170603550405131066393230303965383533623662303435301e170d3136303532363030303030305a170d3236303532343030303030305a301b311930170603550405131066393230303965383533623662303435302a300506032b65700321009ab384dc3cd953573d8ded8b4328ec0159cced8e3e829cfc10ccc1d56cf9661ea3233021300f0603551d130101ff040530030101ff300e0603551d0f0101ff040403020204300506032b65700341008a3632e9669172717174b822b53495bbab32e0c13984a98e4f61d2f98d608785148bed5bc2e8499bb52a76872d5aa57d03bbba1a01fb172d1d6a8f69d4c84609";

/// The certificate of a phone's key, which that authority signed.
const PHONE: &str = "3081fa3081ada003020102020103300506032b6570301b311930170603550405131066393230303965383533623662303435301e170d3234303130313030303030305a170d3439303130313030303030305a301f311d301b06035504030c14416e64726f6964204b657973746f7265204b6579302a300506032b65700321004514be60cfdc78536f873a8839adaf808ad33c58061ae4431c04f13bf6cd7c9aa3123010300e0603551d0f0101ff040403020780300506032b65700341000ecc3c145de08495aca43c257c3914a7afa93ddaf7b03a40594dc06eef74d7a897c148773228420bfa83f54fde3a0498009927532317b91082cd0dd1200e420e";

#[test]
fn an_authority_of_the_factory_root_s_name_is_held_to_the_root_as_any_other() {
    let read = |der| Certificate::read(&hex(der)).unwrap();
    let roots = [read(NAMED)];
    let chain = [read(PHONE), read(AUTHORITY)];
    let list = StatusList::read(br#"{"entries":{}}"#).unwrap();
    let trust = Trust {
        roots: &roots,
        unrooted: Unrooted::Refused,
        keystore: Keystore::Hardware,
        status_list: Some(&list),
        models: None,
        now: now(),
    };
    let vouched = |dated| {
        let attested = run(rooted(&verifier(), &trust, &chain, dated));
        attested.map_err(|error| error.chain_error())
    };
    // It is not left off as the root's own, so the phone's key is vouched for.
    assert_eq!(vouched(false), Ok(Attestation::CertifiedExpired));
    // Of another format each certificate is held to its dates.
    assert_eq!(vouched(true), Err(Some(ChainError::OutOfDate)));
}
