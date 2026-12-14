use super::*;
use crate::testing::{NONE, SELF, hex};

/// The fixed part of authenticator data with `flags` and a counter of 7.
fn fixed(flags: u8) -> Vec<u8> {
    [&[0xaa; 32][..], &[flags], &7_u32.to_be_bytes()].concat()
}

/// Attested data: an AAGUID, an id of `id` bytes, and `key`.
fn attested(id: usize, key: &[u8]) -> Vec<u8> {
    [
        &[0xbb; 16][..],
        &u16::try_from(id).unwrap().to_be_bytes(),
        &vec![0xcc; id],
        key,
    ]
    .concat()
}

#[test]
fn authenticator_data_is_read_as_its_flags_say() {
    let data = fixed(0x1d);
    let read = AuthenticatorData::read(&data).unwrap();
    assert_eq!(read.rp_id_hash(), [0xaa; 32]);
    assert!(
        read.user_present()
            && read.user_verified()
            && read.backup_eligible()
            && read.backup_state()
    );
    assert_eq!(read.sign_count(), 7);
    assert_eq!((read.attested(), read.extensions()), (None, None));
    let bare = fixed(0x22);
    let none = AuthenticatorData::read(&bare).unwrap();
    assert!(
        !none.user_present()
            && !none.user_verified()
            && !none.backup_eligible()
            && !none.backup_state()
    );
    let key = hex("a10102");
    let data = [fixed(0x41), attested(3, &key)].concat();
    let read = AuthenticatorData::read(&data).unwrap();
    let passkey = read.attested().unwrap();
    assert_eq!(
        (passkey.aaguid(), passkey.id(), passkey.key()),
        (&[0xbb; 16], &[0xcc; 3][..], &key[..])
    );
    let extensions = hex("a16b6372656450726f7465637402");
    let data = [fixed(0xc1), attested(0, &key), extensions.clone()].concat();
    assert_eq!(
        AuthenticatorData::read(&data).unwrap().extensions(),
        Some(&extensions[..])
    );
    let data = [fixed(0x81), extensions.clone()].concat();
    assert_eq!(
        AuthenticatorData::read(&data).unwrap().extensions(),
        Some(&extensions[..])
    );
    for example in [&NONE, &SELF] {
        AuthenticatorData::read(&hex(example.authenticator_data)).unwrap();
    }
}

#[test]
fn authenticator_data_not_written_as_its_flags_say_is_refused() {
    let key = hex("a10102");
    let deep = hex("a1616ba1616ba1616ba1616b00");
    let wide = [
        &[0xb8, 65][..],
        &(0..65_u8)
            .flat_map(|at| [0x61, 0x41 + (at % 26), 0x00])
            .collect::<Vec<_>>(),
    ]
    .concat();
    let cases = [
        fixed(0x01)[..36].to_vec(),
        [fixed(0x01), vec![0]].concat(),
        [fixed(0x41), attested(3, &key)[..20].to_vec()].concat(),
        [
            fixed(0x41),
            [&[0xbb; 16][..], &[0x00, 0x05], &[0xcc; 4]].concat(),
        ]
        .concat(),
        [fixed(0x41), attested(3, &[])].concat(),
        [fixed(0x41), attested(3, &hex("a2010203"))].concat(),
        [fixed(0x41), attested(3, &key), vec![0xa0]].concat(),
        fixed(0x81),
        [fixed(0x81), hex("a1016100")].concat(),
        [fixed(0x81), hex("80")].concat(),
        [fixed(0x81), hex("a0"), vec![0]].concat(),
        [fixed(0x81), deep].concat(),
        [fixed(0x81), wide].concat(),
        [fixed(0x81), [&hex("a1616b5910")[..], &[0; 4096]].concat()].concat(),
    ];
    for data in cases {
        assert_eq!(
            AuthenticatorData::read(&data),
            Err(Error::new(Kind::AuthenticatorData)),
            "{data:02x?}"
        );
    }
}

#[test]
fn app_attest_s_data_has_its_extensions_read_wherever_bytes_follow() {
    // A COSE key of one member, {1: 2}, and an extension, {"a": 1}.
    let key = hex("a10102");
    let extensions = hex("a1616101");
    let data = [fixed(0x40), attested(2, &key), extensions.clone()].concat();
    assert_eq!(
        AuthenticatorData::read(&data).unwrap_err().reason(),
        Kind::AuthenticatorData
    );
    let read = AuthenticatorData::read_unflagged(&data).unwrap();
    assert_eq!(read.extensions(), Some(&extensions[..]));
    assert_eq!(read.attested().unwrap().key(), &key[..]);
    // Flagged, they are read as ever; with nothing after the key, there
    // are none; and what follows must be extensions.
    let flagged = [fixed(0xc0), attested(2, &key), extensions.clone()].concat();
    assert_eq!(
        AuthenticatorData::read_unflagged(&flagged)
            .unwrap()
            .extensions(),
        Some(&extensions[..])
    );
    let bare = [fixed(0x40), attested(2, &key)].concat();
    assert_eq!(
        AuthenticatorData::read_unflagged(&bare)
            .unwrap()
            .extensions(),
        None
    );
    let flagged_bare = [fixed(0xc0), attested(2, &key)].concat();
    assert!(AuthenticatorData::read_unflagged(&flagged_bare).is_err());
    let listed = [fixed(0x40), attested(2, &key), hex("8100")].concat();
    assert!(AuthenticatorData::read_unflagged(&listed).is_err());
    let numbered = [fixed(0x00), hex("a10101")].concat();
    assert!(AuthenticatorData::read_unflagged(&numbered).is_err());
    let fixed_alone = fixed(0x00);
    assert_eq!(
        AuthenticatorData::read_unflagged(&fixed_alone)
            .unwrap()
            .extensions(),
        None
    );
}
