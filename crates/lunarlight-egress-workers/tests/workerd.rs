//! The suites of every connection adapter, inside workerd, against servers
//! on this machine whose certificate the run makes for itself.
//!
//! It runs on the machine the servers are on, and builds the Worker for
//! wasm32 itself.
#![cfg(not(target_family = "wasm"))]

use std::fs;
use std::process::Command;

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DistinguishedName, DnType, IsCa, KeyPair,
};

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn workers_passes_the_suites_inside_workerd() {
    // An authority the Worker trusts, and a certificate it signed for the
    // host every case is served on. Each is named for itself: a certificate
    // named as its issuer is taken by workerd's TLS as signed by itself, and
    // refused as no authority's.
    let mut authority = CertificateParams::new(Vec::<String>::new()).unwrap();
    authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    authority.distinguished_name = named("Lunarlight test authority");
    let authority = CertifiedIssuer::self_signed(authority, KeyPair::generate().unwrap()).unwrap();
    let key = KeyPair::generate().unwrap();
    let mut served = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    served.distinguished_name = named("localhost");
    let served = served.signed_by(&key, &authority).unwrap();
    let made = std::env::temp_dir().join(format!("lunarlight-workers-{}", std::process::id()));
    fs::create_dir_all(&made).unwrap();
    let paths = [
        ("authority.der", authority.der().to_vec()),
        ("served.der", served.der().to_vec()),
        ("key.der", key.serialize_der()),
    ]
    .map(|(name, der)| {
        let path = made.join(name);
        fs::write(&path, der).unwrap();
        path
    });
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workerd.mjs");
    let ran = Command::new("node").arg(script).args(&paths).output();
    fs::remove_dir_all(&made).unwrap();
    let ran = ran.unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let failed = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(said.trim(), "it conforms", "{failed}");
}

/// A name of `common` alone.
fn named(common: &str) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    name.push(DnType::CommonName, common);
    name
}
