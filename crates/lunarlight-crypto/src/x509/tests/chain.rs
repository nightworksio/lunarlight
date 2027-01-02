//! What a chain vouches for, and the first rule of the module it breaks
//! where it vouches for nothing.

use super::*;

#[test]
fn a_key_certified_by_an_authority_the_root_signed_reads_back_to_it() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let own = between.certify(Vec::new());
    assert_eq!(
        checked(&[own.clone(), between.certificate.clone()], &[&root]),
        Ok(())
    );
    assert_eq!(
        checked(
            &[own, between.certificate, root.certificate.clone()],
            &[&root]
        ),
        Ok(())
    );
}

#[test]
fn a_key_the_root_signed_reads_back_to_it_with_the_root_or_without() {
    let root = Authority::root("root", 1);
    let own = root.certify(Vec::new());
    assert_eq!(checked(std::slice::from_ref(&own), &[&root]), Ok(()));
    assert_eq!(checked(&[own, root.certificate.clone()], &[&root]), Ok(()));
}

#[test]
fn a_certificate_carrying_a_roots_name_without_its_signature_anchors_nothing() {
    let root = Authority::root("root", 1);
    let forger = Authority::root("root", 9);
    let own = forger.certify(Vec::new());
    assert_eq!(
        checked(std::slice::from_ref(&own), &[&root]),
        Err(ChainError::NoRoot)
    );
    assert_eq!(
        checked(&[own, forger.certificate], &[&root]),
        Err(ChainError::NoRoot)
    );
    // Of two roots of the same name, the one that signed it anchors it.
    let real = root.certify(Vec::new());
    assert_eq!(
        checked(&[real], &[&Authority::root("root", 9), &root]),
        Ok(())
    );
}

#[test]
fn a_root_alone_is_never_its_own_anchor() {
    let root = Authority::root("root", 1);
    assert_eq!(
        checked(std::slice::from_ref(&root.certificate), &[&root]),
        Err(ChainError::NoRoot)
    );
    // Nor is another issue of it, of the same name and key.
    let again = Draft::new("root", &root.key, "root")
        .with(vec![authority(Some(3))])
        .certificate(&root.key);
    assert_eq!(checked(&[again], &[&root]), Err(ChainError::NoRoot));
}

#[test]
fn a_chain_missing_its_intermediate_is_refused() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let own = between.certify(Vec::new());
    assert_eq!(
        checked(&[own.clone(), root.certificate.clone()], &[&root]),
        Err(ChainError::Unlinked)
    );
    assert_eq!(checked(&[own], &[&root]), Err(ChainError::NoRoot));
}

#[test]
fn an_intermediate_that_is_no_authority_signs_nothing() {
    let root = Authority::root("root", 1);
    let impostor = root.below("impostor", 2, Vec::new());
    let own = impostor.certify(Vec::new());
    assert_eq!(
        checked(&[own.clone(), impostor.certificate], &[&root]),
        Err(ChainError::NotAnAuthority)
    );
    let constrained = extension(BASIC_CONSTRAINTS, true, &sequence(&[]));
    let not = root.below("not", 3, vec![constrained]);
    assert_eq!(
        checked(&[not.certify(Vec::new()), not.certificate], &[&root]),
        Err(ChainError::NotAnAuthority)
    );
}

#[test]
fn an_authority_whose_key_may_not_sign_certificates_signs_none() {
    let root = Authority::root("root", 1);
    // A digital signature only: bit 0.
    let signing = extension(KEY_USAGE, true, &tlv(0x03, &[7, 0x80]));
    let narrow = root.below("narrow", 2, vec![authority(None), signing]);
    assert!(!narrow.certificate.may_sign_certificates());
    assert_eq!(
        checked(&[narrow.certify(Vec::new()), narrow.certificate], &[&root]),
        Err(ChainError::NotAnAuthority)
    );
    // Certificates: bit 5.
    let certifying = extension(KEY_USAGE, true, &tlv(0x03, &[2, 0x04]));
    let wide = root.below("wide", 3, vec![authority(None), certifying]);
    assert!(wide.certificate.may_sign_certificates());
    assert_eq!(
        checked(&[wide.certify(Vec::new()), wide.certificate], &[&root]),
        Ok(())
    );
}

#[test]
fn a_root_is_held_to_the_length_of_path_it_allows() {
    let root = Authority::root("root", 1);
    let limited = |longest| Authority {
        certificate: Draft::new("root", &root.key, "root")
            .with(vec![authority(longest)])
            .certificate(&root.key),
        ..Authority::root("root", 1)
    };
    let below = root.below("below", 2, vec![authority(None)]);
    let chain = [below.certify(Vec::new()), below.certificate];
    assert_eq!(
        checked(&chain, &[&limited(Some(0))]),
        Err(ChainError::PathTooLong)
    );
    assert_eq!(checked(&chain, &[&limited(Some(1))]), Ok(()));
    assert_eq!(checked(&chain, &[&limited(None)]), Ok(()));
    // Another issue of the root that allows it is enough, in either place.
    for pair in [[Some(0), Some(1)], [Some(1), Some(0)]] {
        let roots = pair.map(limited);
        assert_eq!(checked(&chain, &[&roots[0], &roots[1]]), Ok(()));
    }
    // An issue of the root at the chain's end is the root, and no authority
    // between.
    let own = root.certify(Vec::new());
    let ended = [own, limited(Some(0)).certificate];
    assert_eq!(checked(&ended, &[&limited(Some(0))]), Ok(()));
}

#[test]
fn an_authority_held_to_no_authorities_below_it_signs_no_authority() {
    let root = Authority::root("root", 1);
    let narrow = root.below("narrow", 2, vec![authority(Some(0))]);
    let under = narrow.below("under", 3, vec![authority(None)]);
    let own = under.certify(Vec::new());
    assert_eq!(
        checked(
            &[own, under.certificate, narrow.certificate.clone()],
            &[&root]
        ),
        Err(ChainError::PathTooLong)
    );
    let direct = narrow.certify(Vec::new());
    assert_eq!(checked(&[direct, narrow.certificate], &[&root]), Ok(()));
    let one = root.below("one", 4, vec![authority(Some(1))]);
    let under = one.below("under", 5, vec![authority(Some(0))]);
    let own = under.certify(Vec::new());
    assert_eq!(
        checked(&[own, under.certificate, one.certificate], &[&root]),
        Ok(())
    );
}

#[test]
fn a_chain_to_another_root_is_refused() {
    let root = Authority::root("root", 1);
    let other = Authority::root("other", 2);
    let own = other.certify(Vec::new());
    assert_eq!(
        checked(&[own, other.certificate], &[&root]),
        Err(ChainError::NoRoot)
    );
    assert_eq!(
        checked(&[root.certify(Vec::new())], &[]),
        Err(ChainError::NoRoot)
    );
}

#[test]
fn certificates_out_of_date_are_refused_and_the_keys_own_dates_can_be_set_aside() {
    let root = Authority::root("root", 1);
    let mut draft = Draft::new("own", &key(7), "root");
    draft.not_after = utc("251231235959Z");
    let own = draft.certificate(&root.key);
    let roots = [root.certificate.clone()];
    let check = Check::new(&roots, moment());
    let chain = [own, root.certificate.clone()];
    assert_eq!(
        ready(check.verify(&Fake, &chain)),
        Err(ChainError::OutOfDate)
    );
    let lenient = check.ignoring_the_keys_dates();
    assert_eq!(ready(lenient.verify(&Fake, &chain)), Ok(()));
    let long_ago: Timestamp = "2000-01-01T00:00:00Z".parse().unwrap();
    let before = Check::new(&roots, long_ago).ignoring_the_keys_dates();
    assert_eq!(
        ready(before.verify(&Fake, &chain)),
        Err(ChainError::OutOfDate)
    );
}

#[test]
fn a_root_out_of_date_anchors_nothing_unless_its_dates_are_set_aside() {
    let root = Authority::root("root", 1);
    let own = root.certify(Vec::new());
    let chain = [own.clone()];
    let mut draft = Draft::new("root", &root.key, "root").with(vec![authority(None)]);
    draft.not_after = utc("260101000000Z");
    let expired = draft.certificate(&root.key);
    let roots = [expired.clone()];
    let check = Check::new(&roots, moment());
    assert_eq!(
        ready(check.verify(&Fake, &chain)),
        Err(ChainError::RootOutOfDate)
    );
    let lenient = check.ignoring_the_roots_dates();
    assert_eq!(ready(lenient.verify(&Fake, &chain)), Ok(()));
    // Its dates are its own: the keys' set aside, it is still held to them.
    let keys = check.ignoring_the_keys_dates();
    assert_eq!(
        ready(keys.verify(&Fake, &chain)),
        Err(ChainError::RootOutOfDate)
    );
    // Another issue of the root that holds is enough, in either order.
    let both = [expired.clone(), root.certificate.clone()];
    assert_eq!(
        ready(Check::new(&both, moment()).verify(&Fake, &chain)),
        Ok(())
    );
    let both = [root.certificate.clone(), expired];
    assert_eq!(
        ready(Check::new(&both, moment()).verify(&Fake, &chain)),
        Ok(())
    );
    // A root of the name that signed nothing is no root of it, whatever
    // its dates.
    let forged = Authority::root("root", 9).certify(Vec::new());
    assert_eq!(
        ready(check.verify(&Fake, &[forged])),
        Err(ChainError::NoRoot)
    );
    // A root not yet in force is out of date too, and one in force from
    // its first second to its last holds.
    let mut draft = Draft::new("root", &root.key, "root").with(vec![authority(None)]);
    draft.not_before = utc("260601000001Z");
    let early = [draft.certificate(&root.key)];
    assert_eq!(
        ready(Check::new(&early, moment()).verify(&Fake, &chain)),
        Err(ChainError::RootOutOfDate)
    );
    let mut draft = Draft::new("root", &root.key, "root").with(vec![authority(None)]);
    draft.not_before = utc("260601000000Z");
    draft.not_after = utc("260601000000Z");
    let instant = [draft.certificate(&root.key)];
    assert_eq!(
        ready(Check::new(&instant, moment()).verify(&Fake, &chain)),
        Ok(())
    );
}

#[test]
fn a_certificate_holds_from_its_first_moment_to_its_last() {
    let certificate = Draft::new("own", &key(7), "root").certificate(&key(1));
    let first: Timestamp = "2025-01-01T00:00:00Z".parse().unwrap();
    let last: Timestamp = "2035-01-01T00:00:00Z".parse().unwrap();
    let second = jiff::SignedDuration::from_secs(1);
    assert_eq!(
        (certificate.not_before(), certificate.not_after()),
        (first.as_second(), last.as_second())
    );
    assert!(certificate.holds_at(first) && certificate.holds_at(last));
    assert!(!certificate.holds_at(first - second));
    assert!(!certificate.holds_at(last + second));
}

#[test]
fn nothing_that_is_not_a_short_chain_is_checked() {
    let root = Authority::root("root", 1);
    assert_eq!(checked(&[], &[&root]), Err(ChainError::Empty));
    let between = root.below("between", 2, vec![authority(None)]);
    let long = vec![between.certificate; MOST_CHAIN + 1];
    assert_eq!(checked(&long, &[&root]), Err(ChainError::TooLong));
}

#[test]
fn a_certificate_carrying_a_critical_extension_nothing_here_reads_is_refused() {
    let root = Authority::root("root", 1);
    let unknown = extension("1.2.3.4", true, &[0x05, 0x00]);
    let own = root.certify(vec![unknown]);
    assert!(!own.understood());
    assert_eq!(
        checked(&[own], &[&root]),
        Err(ChainError::CriticalExtension)
    );
    let known = extension("1.2.3.4", false, &[0x05, 0x00]);
    assert_eq!(checked(&[root.certify(vec![known])], &[&root]), Ok(()));
}

#[test]
fn a_certificate_marking_a_constraint_nothing_here_holds_to_critical_is_refused() {
    let root = Authority::root("root", 1);
    let constraints = [
        ("2.5.29.36", sequence(&[&tlv(0x80, &[0])])),
        ("2.5.29.54", tlv(0x02, &[0])),
    ];
    for (named, content) in constraints {
        let own = root.certify(vec![extension(named, false, &content)]);
        assert_eq!(checked(&[own], &[&root]), Ok(()), "{named}");
        let own = root.certify(vec![extension(named, true, &content)]);
        assert_eq!(
            checked(&[own], &[&root]),
            Err(ChainError::CriticalExtension),
            "{named}"
        );
    }
    for understood in UNDERSTOOD.iter().skip(3) {
        let own = root.certify(vec![extension(understood, true, &[0x05, 0x00])]);
        assert!(own.understood(), "{understood}");
    }
}

#[test]
fn a_certificate_signed_under_another_algorithm_than_its_signed_part_names_is_refused() {
    let mut draft = Draft::new("own", &key(7), "root");
    draft.outer = Some(sequence(&[&oid("1.2.840.10045.4.3.2")]));
    assert_eq!(draft.read(&key(1)), Err(X509Error::Malformed));
}

#[test]
fn a_certificate_signed_under_an_algorithm_not_accepted_is_refused() {
    let root = Authority::root("root", 1);
    let roots = [root.certificate.clone()];
    let mut draft = Draft::new("own", &key(7), "root");
    // ECDSA by an Ed25519 key is no algorithm at all.
    draft.algorithm = sequence(&[&oid("1.2.840.10045.4.3.2")]);
    let own = draft.certificate(&root.key);
    assert_eq!(own.signed_with(&root.key), None);
    let check = Check::new(&roots, moment());
    assert_eq!(
        ready(check.verify(&Fake, std::slice::from_ref(&own))),
        Err(ChainError::NoRoot)
    );
    let between = root.below("between", 2, vec![authority(None)]);
    let mut draft = Draft::new("own", &key(7), "between");
    draft.algorithm = sequence(&[&oid("1.2.840.10045.4.3.2")]);
    let chain = [draft.certificate(&between.key), between.certificate.clone()];
    assert_eq!(
        ready(check.verify(&Fake, &chain)),
        Err(ChainError::UnacceptedAlgorithm)
    );
    // Ed25519 accepted no more.
    let own = between.certify(Vec::new());
    let chain = [own, between.certificate];
    let narrow = check.accepting(&[Algorithm::EcdsaP256Sha256]);
    assert_eq!(
        ready(narrow.verify(&Fake, &chain)),
        Err(ChainError::UnacceptedAlgorithm)
    );
    assert!(!ACCEPTED.contains(&Algorithm::RsaPkcs1Sha1));
}

#[test]
fn a_signature_that_does_not_hold_or_that_the_verifier_refuses_signs_nothing() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let forged = Draft::new("own", &key(7), "between").certificate(&key(3));
    assert_eq!(
        checked(&[forged, between.certificate.clone()], &[&root]),
        Err(ChainError::Unsigned)
    );
    let roots = [root.certificate.clone()];
    let chain = [between.certify(Vec::new()), between.certificate];
    let check = Check::new(&roots, moment());
    assert_eq!(
        ready(check.verify(&Refusing, &chain)),
        Err(ChainError::Unsigned)
    );
}

/// A verifier that checks no Ed25519, as one built without a kind of key
/// does not check that kind.
struct Without;

impl crate::Verifier for Without {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: crate::VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        let unsupported = algorithm == Algorithm::Ed25519;
        let checked = ready(Fake.verify(algorithm, key, message, signature));
        now(if unsupported {
            Err(CryptoError::Unsupported { algorithm })
        } else {
            checked
        })
    }
}

#[test]
fn an_algorithm_nobody_checks_here_is_said_to_be_that() {
    let ca = key(1);
    let root = Draft::new("ca", &ca, "ca")
        .with(vec![authority(None)])
        .certificate(&ca);
    let between = Draft::new("between", &key(2), "ca")
        .with(vec![authority(None)])
        .certificate(&ca);
    let own = Draft::new("own", &key(3), "ca").certificate(&ca);
    let below = Draft::new("own", &key(3), "between").certificate(&key(2));
    // A root of the same name whose key signed nothing of it.
    let other = Draft::new("ca", &key(4), "ca")
        .with(vec![authority(None)])
        .certificate(&key(4));
    let unsupported = Err(ChainError::UnsupportedAlgorithm);
    let roots = [other, root];
    let check = Check::new(&roots, moment());
    assert_eq!(
        ready(check.verify(&Fake, std::slice::from_ref(&own))),
        Ok(())
    );
    assert_eq!(ready(check.verify(&Without, &[own])), unsupported);
    let chain = [below, between];
    assert_eq!(ready(check.verify(&Fake, &chain)), Ok(()));
    assert_eq!(ready(check.verify(&Without, &chain)), unsupported);
    // A chain to no root given is that, whatever is checked.
    let stranger = Draft::new("own", &key(3), "elsewhere").certificate(&key(5));
    let refused = ready(check.verify(&Without, &[stranger]));
    assert_eq!(refused, Err(ChainError::NoRoot));
}
