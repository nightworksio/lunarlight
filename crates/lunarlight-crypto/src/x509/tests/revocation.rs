//! Which certificates a revocation list takes back, and what a chain held
//! to such lists is refused for.

use super::super::revocation::DISTRIBUTION_POINTS;
use super::*;

/// What a revocation list is made of, each part as it is written.
#[derive(Clone)]
struct Written {
    version: Option<Vec<u8>>,
    algorithm: Vec<u8>,
    outer: Vec<u8>,
    issuer: Vec<u8>,
    this_update: Vec<u8>,
    next_update: Vec<u8>,
    revoked: Vec<Vec<u8>>,
    extensions: Option<Vec<Vec<u8>>>,
}

impl Written {
    /// A list `authority` writes, good through 2026, that takes back the
    /// serial numbers `serials`.
    fn new(authority: &Authority, serials: &[u8]) -> Self {
        Self {
            version: Some(tlv(0x02, &[1])),
            algorithm: ed25519_algorithm(),
            outer: ed25519_algorithm(),
            issuer: name(&authority.name),
            this_update: utc("260101000000Z"),
            next_update: utc("261231235959Z"),
            revoked: serials
                .iter()
                .map(|serial| entry(&[*serial], &[]))
                .collect(),
            extensions: None,
        }
    }

    fn der(&self, by: &PublicKey) -> Vec<u8> {
        let entries = if self.revoked.is_empty() {
            Vec::new()
        } else {
            tlv(0x30, &self.revoked.concat())
        };
        let extensions = self
            .extensions
            .as_ref()
            .map(|list| tlv(0xa0, &tlv(0x30, &list.concat())))
            .unwrap_or_default();
        let signed = sequence(&[
            &self.version.clone().unwrap_or_default(),
            &self.algorithm,
            &self.issuer,
            &self.this_update,
            &self.next_update,
            &entries,
            &extensions,
        ]);
        let signature = [vec![0], fake(by, &signed)].concat();
        sequence(&[&signed, &self.outer, &tlv(0x03, &signature)])
    }

    fn read(&self, by: &PublicKey) -> Result<RevocationList, X509Error> {
        RevocationList::read(&self.der(by))
    }
}

/// What a case changes of a list, by its name.
type Change = (&'static str, fn(&mut Written));

/// An entry that takes back the serial number `serial`, with `rest` after
/// its date.
fn entry(serial: &[u8], rest: &[u8]) -> Vec<u8> {
    sequence(&[&tlv(0x02, serial), &utc("260101000000Z"), rest])
}

/// A key's own certificate of the serial number `serial`, which `issuer`
/// signed.
fn numbered(issuer: &Authority, serial: u8) -> Certificate {
    let mut draft = Draft::new("own", &key(0x77), &issuer.name);
    draft.serial = tlv(0x02, &[serial]);
    draft.certificate(&issuer.key)
}

/// What checking `chain` to `root` against `lists` at the test moment
/// answers.
fn against(
    chain: &[Certificate],
    root: &Authority,
    lists: &[RevocationList],
) -> Result<(), ChainError> {
    let roots = [root.certificate.clone()];
    ready(
        Check::new(&roots, moment())
            .against(lists)
            .verify(&Fake, chain),
    )
}

#[test]
fn a_list_says_whose_it_is_when_it_is_good_and_whom_it_takes_back() {
    let root = Authority::root("root", 1);
    let list = Written::new(&root, &[7, 9]).read(&root.key).unwrap();
    assert_eq!(list.issuer(), root.certificate.subject());
    assert_eq!(list.this_update(), 1_767_225_600);
    assert_eq!(list.next_update(), 1_798_761_599);
    assert_eq!((list.len(), list.is_empty()), (2, false));
    assert!(list.understood());
    assert!(list.names(&numbered(&root, 7)));
    assert!(!list.names(&numbered(&root, 8)));
    let at = |second| list.holds_at(Timestamp::from_second(second).unwrap());
    assert!(at(1_767_225_600) && at(1_798_761_599));
    assert!(!at(1_767_225_599) && !at(1_798_761_600));
    assert_eq!(
        format!("{list:?}"),
        format!(
            "RevocationList {{ issuer: {:?}, this_update: 1767225600, next_update: 1798761599, revoked: 2, understood: true, .. }}",
            list.issuer()
        )
    );
    let none = Written::new(&root, &[]).read(&root.key).unwrap();
    assert_eq!((none.len(), none.is_empty()), (0, true));
}

#[test]
fn a_negative_serial_number_is_another_than_its_magnitude() {
    let root = Authority::root("root", 1);
    let mut written = Written::new(&root, &[]);
    // -1, written `ff`.
    written.revoked = vec![entry(&[0xff], &[])];
    let list = written.read(&root.key).unwrap();
    assert!(!list.names(&numbered(&root, 1)));
    assert!(list.names(&numbered(&root, 0xff)));
}

#[test]
fn what_is_not_one_list_in_der_is_not_read() {
    let root = Authority::root("root", 1);
    let good = Written::new(&root, &[7]);
    assert!(good.read(&root.key).is_ok());
    let cases: [Change; 12] = [
        ("version", |list| list.version = Some(tlv(0x02, &[2]))),
        ("algorithm", |list| list.outer = sequence(&[&oid("1.2.3")])),
        ("no name", |list| list.issuer = Vec::new()),
        ("no next", |list| list.next_update = Vec::new()),
        ("no date", |list| list.this_update = utc("261301000000Z")),
        ("no serial", |list| list.revoked = vec![sequence(&[])]),
        ("a serial of zero", |list| {
            list.revoked = vec![entry(&[0], &[])];
        }),
        ("an entry of no date", |list| {
            list.revoked = vec![sequence(&[&tlv(0x02, &[7])])];
        }),
        ("an entry with more", |list| {
            let more = [sequence(&[&extension("1.2.3", false, &[])]), tlv(0x05, &[])];
            list.revoked = vec![entry(&[7], &more.concat())];
        }),
        ("an entry's extensions", |list| {
            list.revoked = vec![entry(&[7], &tlv(0x05, &[]))];
        }),
        ("no extension", |list| list.extensions = Some(Vec::new())),
        ("extensions of version 1", |list| {
            list.version = None;
            list.extensions = Some(vec![extension("1.2.3", false, &[])]);
        }),
    ];
    for (named, change) in cases {
        let mut list = good.clone();
        change(&mut list);
        let refused = list.read(&root.key).err();
        assert_eq!(refused, Some(X509Error::UnreadableList), "{named}");
    }
    let der = good.der(&root.key);
    let after = [der.as_slice(), &[0]].concat();
    let refused = Err(X509Error::UnreadableList);
    assert_eq!(RevocationList::read(&after), refused);
    for cut in 0..der.len() {
        assert_eq!(RevocationList::read(&der[..cut]), refused, "{cut}");
    }
}

/// The DER of `body` under a `SEQUENCE`'s tag, whatever its length is.
fn long(body: &[u8]) -> Vec<u8> {
    [der::header(Tag::SEQUENCE, body.len()), body.to_vec()].concat()
}

/// A list of `root`'s that takes back every number of `entries` alike, its
/// signature `more` bytes longer than one.
fn of_length(root: &Authority, entries: usize, more: usize) -> Vec<u8> {
    let one = entry(&[7], &[]);
    let signed = long(
        &[
            tlv(0x02, &[1]),
            ed25519_algorithm(),
            name(&root.name),
            utc("260101000000Z"),
            utc("261231235959Z"),
            long(&one.repeat(entries)),
        ]
        .concat(),
    );
    let signature = vec![0; more.saturating_add(2)];
    long(&[signed, ed25519_algorithm(), tlv(0x03, &signature)].concat())
}

#[test]
fn a_list_is_read_up_to_its_most_bytes() {
    let root = Authority::root("root", 1);
    let bytes = entry(&[7], &[]).len();
    // Every length on the way takes as many bytes, so each entry adds its own.
    let few = 100_000 / bytes;
    let beside = of_length(&root, few, 0).len() - few * bytes;
    let (most, more) = (
        (MOST_LIST_BYTES - beside) / bytes,
        (MOST_LIST_BYTES - beside) % bytes,
    );
    let longest = of_length(&root, most, more);
    assert_eq!(longest.len(), MOST_LIST_BYTES);
    assert!(RevocationList::read(&longest).is_ok());
    let past = of_length(&root, most, more + 1);
    assert_eq!(past.len(), MOST_LIST_BYTES + 1);
    let refused = Err(X509Error::UnreadableList);
    assert_eq!(RevocationList::read(&past), refused);
}

#[test]
fn a_list_of_version_1_is_read() {
    let root = Authority::root("root", 1);
    let mut list = Written::new(&root, &[7]);
    list.version = None;
    assert!(list.read(&root.key).unwrap().names(&numbered(&root, 7)));
}

#[test]
fn a_chain_holds_where_a_list_of_each_issuer_takes_none_of_it_back() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let own = numbered(&between, 7);
    let chain = [own, between.certificate.clone()];
    let above = Written::new(&root, &[8]).read(&root.key).unwrap();
    let below = Written::new(&between, &[8]).read(&between.key).unwrap();
    let both = [above.clone(), below.clone()];
    assert_eq!(against(&chain, &root, &both), Ok(()));
    // With the root at its end, which no list answers for.
    let [own, upper] = chain.clone();
    let whole = [own, upper, root.certificate.clone()];
    assert_eq!(against(&whole, &root, &both), Ok(()));
    // Not even one that names it: the root is of the serial number 1.
    let ending = [numbered(&root, 7), root.certificate.clone()];
    let itself = Written::new(&root, &[1]).read(&root.key).unwrap();
    assert!(itself.names(&root.certificate));
    assert_eq!(against(&ending, &root, &[itself]), Ok(()));
    // Another of the root's name, or of its key, is not the root.
    let seven = Written::new(&root, &[7]).read(&root.key).unwrap();
    for (subject, key) in [("root", key(3)), ("own", root.key.clone())] {
        let mut draft = Draft::new(subject, &key, &root.name);
        draft.serial = tlv(0x02, &[7]);
        let chain = [draft.certificate(&root.key)];
        let refused = against(&chain, &root, std::slice::from_ref(&seven));
        assert_eq!(refused, Err(ChainError::Revoked), "{subject}");
    }
    // One of the two alone leaves a certificate nobody answered for.
    let unknown = Err(ChainError::RevocationUnknown);
    assert_eq!(against(&chain, &root, &[above]), unknown);
    assert_eq!(against(&chain, &root, &[below]), unknown);
    assert_eq!(against(&chain, &root, &[]), unknown);
}

#[test]
fn a_certificate_its_issuer_took_back_is_refused_wherever_it_stands() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let chain = [numbered(&between, 7), between.certificate.clone()];
    let none = |by: &Authority| Written::new(by, &[]).read(&by.key).unwrap();
    // The authority's own certificate is of the serial number 1.
    let upper = Written::new(&root, &[1]).read(&root.key).unwrap();
    let lower = Written::new(&between, &[7]).read(&between.key).unwrap();
    let revoked = Err(ChainError::Revoked);
    assert_eq!(against(&chain, &root, &[upper, none(&between)]), revoked);
    let lists = [none(&root), lower.clone()];
    assert_eq!(against(&chain, &root, &lists), revoked);
    // One list that takes it back is enough, in whatever order they stand.
    let lists = [none(&root), none(&between), lower.clone()];
    assert_eq!(against(&chain, &root, &lists), revoked);
    let lists = [none(&root), lower, none(&between)];
    assert_eq!(against(&chain, &root, &lists), revoked);
}

#[test]
fn a_list_answers_only_where_its_issuer_signed_it_and_it_is_good() {
    let root = Authority::root("root", 1);
    let chain = [numbered(&root, 7)];
    let good = Written::new(&root, &[]);
    let answers =
        |list: &Written, by: &PublicKey| against(&chain, &root, &[list.read(by).unwrap()]).is_ok();
    assert!(answers(&good, &root.key));
    assert!(!answers(&good, &key(9)), "signed by another key");
    let cases: [Change; 5] = [
        ("another's", |list| list.issuer = name("other")),
        ("not yet", |list| list.this_update = utc("260601000001Z")),
        ("no more", |list| list.next_update = utc("260531235959Z")),
        ("a part of a list", |list| {
            list.extensions = Some(vec![extension("2.5.29.28", true, &[])]);
        }),
        ("another's certificate in it", |list| {
            let other = sequence(&[&extension("2.5.29.29", true, &[])]);
            list.revoked = vec![entry(&[9], &other)];
        }),
    ];
    for (named, change) in cases {
        let mut list = good.clone();
        change(&mut list);
        assert!(!answers(&list, &root.key), "{named}");
    }
    // One that changes what the list says does so unmarked too.
    for unmarked in ["2.5.29.27", "2.5.29.28"] {
        let mut list = good.clone();
        list.extensions = Some(vec![extension(unmarked, false, &[])]);
        assert!(!answers(&list, &root.key), "{unmarked}");
    }
    let mut of_another = good.clone();
    let other = sequence(&[&extension("2.5.29.29", false, &[])]);
    of_another.revoked = vec![entry(&[9], &other)];
    assert!(!answers(&of_another, &root.key));
    // What else is not critical is passed over.
    let mut noted = good.clone();
    noted.extensions = Some(vec![extension("2.5.29.20", false, &[2, 1, 7])]);
    let reason = sequence(&[&extension("2.5.29.21", false, &[0x0a, 1, 1])]);
    noted.revoked = vec![entry(&[9], &reason)];
    assert!(answers(&noted, &root.key));
    // A verifier that refuses the key leaves the list unsigned, and an
    // algorithm the check does not accept does too.
    let roots = [root.certificate.clone()];
    let lists = [good.read(&root.key).unwrap()];
    let check = Check::new(&roots, moment()).against(&lists);
    assert_eq!(ready(check.verify(&Fake, &chain)), Ok(()));
    let mut other = good;
    other.algorithm = sequence(&[&oid("1.2.840.113549.1.1.5")]);
    other.outer = other.algorithm.clone();
    assert!(!answers(&other, &root.key));
}

#[test]
fn an_authority_whose_key_may_not_sign_lists_answers_for_no_certificate() {
    let root = Authority::root("root", 1);
    // Certificates alone, bit 5; and lists too, bit 6.
    for (bits, held) in [([2, 0x04], false), ([1, 0x06], true)] {
        let usage = extension(KEY_USAGE, true, &tlv(0x03, &bits));
        let between = root.below("between", 2, vec![authority(None), usage]);
        assert_eq!(between.certificate.may_sign_lists(), held);
        let chain = [numbered(&between, 7), between.certificate.clone()];
        let lists = [&root, &between].map(|by| Written::new(by, &[]).read(&by.key).unwrap());
        assert_eq!(against(&chain, &root, &lists).is_ok(), held);
    }
    assert!(root.certificate.may_sign_lists());
}

/// A distribution point of the name `[0]` holds, with `rest` after it.
fn point(names: &[&[u8]], rest: &[u8]) -> Vec<u8> {
    sequence(&[&tlv(0xa0, &tlv(0xa0, &names.concat())), rest])
}

#[test]
fn a_certificate_says_where_its_issuers_whole_list_is() {
    let root = Authority::root("root", 1);
    let uri = |text: &str| tlv(0x86, text.as_bytes());
    let named = |points: &[Vec<u8>]| {
        let held = extension(DISTRIBUTION_POINTS, false, &tlv(0x30, &points.concat()));
        root.certify(vec![held]).revocation_points()
    };
    let one = uri("http://crl.example/one.crl");
    let two = uri("http://crl.example/two.crl");
    let host = tlv(0x82, b"crl.example");
    assert_eq!(
        named(&[point(&[&host, &one], &[]), point(&[&two], &[])]),
        ["http://crl.example/one.crl", "http://crl.example/two.crl"]
    );
    // For some reasons alone, written by another authority, relative to an
    // issuer's name, and of no name at all.
    let passed_over = [
        point(&[&one], &tlv(0x81, &[1, 2])),
        point(&[&one], &tlv(0xa2, &host)),
        sequence(&[&tlv(0xa0, &tlv(0xa1, &[]))]),
        sequence(&[]),
        point(&[&two], &[]),
    ];
    assert_eq!(named(&passed_over), ["http://crl.example/two.crl"]);
    // One that is not a point leaves the extension unread.
    assert_eq!(
        named(&[point(&[&one], &[]), tlv(0x05, &[])]),
        [] as [String; 0]
    );
    let without = root.certify(Vec::new());
    assert_eq!(without.revocation_points(), [] as [String; 0]);
}
