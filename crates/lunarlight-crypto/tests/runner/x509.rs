//! What `x509/read/`, `x509/chain/`, `x509/list/`, `x509/points/`,
//! `x509/names/`, `x509/make/`, `x509/issue/`, `x509/authority/`, `pkcs12/`,
//! `pkcs12-read/` and `x5c/` answer, as the head of the runner writes each.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::x509::{
    AlternativeName, Authority, Certificate, ChainError, Check, MadeError, Name, Named, Network,
    Purpose, Reading, RevocationList, SelfSigned, SelfSignedAuthority, X509Error,
};
use lunarlight_crypto::{Algorithm, KeyKind, PrivateKey, PublicKey};
use lunarlight_crypto_rustcrypto::{Bundling, OldAlgorithm, RustCrypto, Unbundling};
use lunarlight_encoding::encode_base64;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::{algorithm, bytes, hex, jwk, pure, seeded, text, unhex};

/// The attributes of `name` as `x509/read/` writes them.
fn attributes(name: &Name) -> Value {
    name.attributes()
        .iter()
        .map(|attribute| json!([attribute.oid(), attribute.text()]))
        .collect()
}

/// What `x509/read/` answers.
pub(super) fn read(input: &Value) -> Result<Value, &'static str> {
    let der = bytes(&input["der"]);
    let reading = match input.get("reading") {
        None => Reading::Lenient,
        Some(named) if named == "strict" => Reading::Strict,
        Some(named) => panic!("a reading of {named}"),
    };
    let read = Certificate::read_as(&der, reading).map_err(X509Error::kind)?;
    assert_eq!(read.der(), der.as_slice());
    // A lenient reading is what `read` reads.
    if reading == Reading::Lenient {
        assert_eq!(Certificate::read(&der).as_ref(), Ok(&read));
    }
    let sign = if read.negative_serial() { "-" } else { "" };
    let extensions: Vec<Value> = read
        .extensions()
        .iter()
        .map(|extension| {
            json!([
                extension.oid(),
                extension.critical(),
                hex(extension.value())
            ])
        })
        .collect();
    // Each extension is found by its type.
    for extension in read.extensions() {
        assert_eq!(read.extension(extension.oid()), Some(extension));
    }
    let constraints = read.basic_constraints().map(|constraints| {
        json!({
            "authority": constraints.authority(),
            "longest_path": constraints.longest_path(),
        })
    });
    Ok(json!({
        "version": read.version(),
        "serial": format!("{sign}{}", hex(read.serial())),
        "issuer": attributes(read.issuer()),
        "subject": attributes(read.subject()),
        "not_before": read.not_before(),
        "not_after": read.not_after(),
        "key": encode_base64(&read.key().to_spki()),
        "extensions": extensions,
        "basic_constraints": constraints,
        "may_sign_certificates": read.may_sign_certificates(),
        "purposes": read.purposes(),
    }))
}

/// What `x509/names/` answers.
pub(super) fn names(input: &Value) -> Result<Value, &'static str> {
    let read = Certificate::read(&bytes(&input["der"])).unwrap();
    let names = read.alternative_names().map_err(X509Error::kind)?;
    let written = names.iter().map(|name| {
        let value = match name {
            AlternativeName::Email(text)
            | AlternativeName::Dns(text)
            | AlternativeName::Uri(text)
            | AlternativeName::Registered(text) => json!(text),
            AlternativeName::Address(IpAddr::V4(address)) => json!(hex(&address.octets())),
            AlternativeName::Address(IpAddr::V6(address)) => json!(hex(&address.octets())),
            AlternativeName::Directory(name) => attributes(name),
            AlternativeName::Other { oid, value } => json!([oid, hex(value)]),
            AlternativeName::X400(content) | AlternativeName::EdiParty(content) => {
                json!(hex(content))
            }
        };
        json!([name.kind(), value])
    });
    Ok(written.collect())
}

/// The certificates `list` holds, each in base64.
fn certificates(list: &Value) -> Vec<Certificate> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|written| Certificate::read(&bytes(written)).unwrap())
        .collect()
}

fn moment(input: &Value) -> jiff::Timestamp {
    jiff::Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap()
}

/// What `x509/chain/` answers.
pub(super) fn chain(input: &Value) -> Result<Value, &'static str> {
    let (chain, roots) = (certificates(&input["chain"]), certificates(&input["roots"]));
    let accepted: Option<Vec<Algorithm>> = input
        .get("accepted")
        .map(|named| named.as_array().unwrap().iter().map(algorithm).collect());
    let mut check = Check::new(&roots, moment(input));
    if let Some(accepted) = &accepted {
        check = check.accepting(accepted);
    }
    if input.get("keys_dates") == Some(&Value::Bool(false)) {
        check = check.ignoring_the_keys_dates();
    }
    if input.get("roots_dates") == Some(&Value::Bool(false)) {
        check = check.ignoring_the_roots_dates();
    }
    if input.get("ends") == Some(&Value::Bool(false)) {
        check = check.ignoring_expiry();
    }
    let lists: Option<Vec<RevocationList>> = input.get("lists").map(|lists| {
        let lists = lists.as_array().unwrap().iter();
        lists
            .map(|list| RevocationList::read(&bytes(list)).unwrap())
            .collect()
    });
    if let Some(lists) = &lists {
        check = check.against(lists);
    }
    let verifier = RustCrypto::verifying();
    match lunarlight_testkit::poll_once(check.verify(&verifier, &chain)) {
        std::task::Poll::Ready(answer) => {
            answer.map(|()| Value::Bool(true)).map_err(ChainError::kind)
        }
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    }
}

/// What `x509/list/` answers.
pub(super) fn list(input: &Value) -> Result<Value, &'static str> {
    let read = RevocationList::read(&bytes(&input["der"])).map_err(X509Error::kind)?;
    Ok(json!({
        "issuer": attributes(read.issuer()),
        "this_update": read.this_update(),
        "next_update": read.next_update(),
        "understood": read.understood(),
        "revoked": read.len(),
    }))
}

/// What `x509/points/` answers.
pub(super) fn points(input: &Value) -> Value {
    let read = Certificate::read(&bytes(&input["der"])).unwrap();
    json!(read.revocation_points())
}

/// What `x5c/` answers.
pub(super) fn x5c(input: &Value) -> Result<Value, &'static str> {
    let token = Compact::read(text(&input["token"])).map_err(JwsError::kind)?;
    let roots = certificates(&input["roots"]);
    let check = Check::new(&roots, moment(input));
    let verifier = RustCrypto::verifying();
    let checked = token.verify_chained(&verifier, algorithm(&input["algorithm"]), &check);
    match lunarlight_testkit::poll_once(checked) {
        std::task::Poll::Ready(answer) => answer
            .map(|own| json!(encode_base64(own.der())))
            .map_err(JwsError::kind),
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    }
}

/// The name a case of `x509/make/` writes: a host's name, or an address's
/// bytes in hex.
fn named(written: &Value) -> Result<Named, MadeError> {
    if let Some(name) = written.get("dns") {
        return Named::dns(text(name));
    }
    let octets = unhex(&written["address"]);
    Ok(Named::Address(match octets.len() {
        4 => IpAddr::V4(Ipv4Addr::from(<[u8; 4]>::try_from(octets).unwrap())),
        _ => IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(octets).unwrap())),
    }))
}

/// What `x509/make/` asks for, each part asked in the order the head of the
/// runner names its refusals.
fn asked(input: &Value) -> Result<SelfSigned, MadeError> {
    let names = input["names"].as_array().unwrap().iter().map(named);
    let mut asked = SelfSigned::new(names.collect::<Result<Vec<_>, _>>()?)?;
    if let Some(name) = input.get("common_name") {
        asked = asked.with_common_name(text(name))?;
    }
    if let Some(from) = input.get("not_before") {
        let to = input["not_after"].as_i64().unwrap();
        asked = asked.holding(from.as_i64().unwrap(), to)?;
    }
    if let Some(purposes) = input.get("purposes") {
        let purposes: Vec<Purpose> = purposes.as_array().unwrap().iter().map(purpose).collect();
        asked = asked.for_purposes(&purposes);
    }
    if let Some(named) = input.get("algorithm") {
        asked = asked.signed_under(algorithm(named));
    }
    Ok(asked)
}

/// What `x509/make/` answers: the certificate's signed part, and its
/// signature where `expected` names one, which is not where the signature
/// may be drawn. It reads back as it was made, and its signature holds by
/// its key over its signed part alone.
pub(super) fn make(input: &Value, expected: &Value) -> Result<Value, &'static str> {
    let asked = asked(input).map_err(|error| error.kind())?;
    let key = jwk(&input["key"])?.private().unwrap().clone();
    let signer = seeded();
    let made = match lunarlight_testkit::poll_once(asked.sign(&signer, &key)) {
        std::task::Poll::Ready(made) => made.map_err(|error| error.kind())?,
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    };
    let public = signer.public_half(&key).unwrap();
    assert_eq!(made.key(), &public);
    Ok(signed(&made, &public, expected))
}

/// What `x509/authority/` answers, as [`make`] does of a certificate for a
/// key. It is an authority a certificate is issued under.
pub(super) fn authority(input: &Value, expected: &Value) -> Result<Value, &'static str> {
    let asked = authority_asked(input).map_err(|error| error.kind())?;
    let key = jwk(&input["key"])?.private().unwrap().clone();
    let signer = seeded();
    let made = match lunarlight_port::poll_once(asked.sign(&signer, &key)) {
        std::task::Poll::Ready(made) => made.map_err(|error| error.kind())?,
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    };
    let public = signer.public_half(&key).unwrap();
    assert_eq!(made.key(), &public);
    assert!(Authority::new(&made, &key).is_ok());
    Ok(signed(&made, &public, expected))
}

/// The authority a case of `x509/authority/` asks for, each part asked in
/// the order the head of the runner names its refusals.
fn authority_asked(input: &Value) -> Result<SelfSignedAuthority, MadeError> {
    let name = text(&input["common_name"]);
    let networks: Vec<Network> = input.get("networks").map_or_else(
        || Ok(Vec::new()),
        |networks| networks.as_array().unwrap().iter().map(network).collect(),
    )?;
    let mut asked = match input["permitted"].as_array() {
        Some(names) => SelfSignedAuthority::permitting(name, names.iter().map(text), &networks)?,
        None => SelfSignedAuthority::of_any_name(name)?,
    };
    if let Some(longest) = input.get("path_length") {
        asked = asked.with_path_length(longest.as_u64().unwrap().try_into().unwrap());
    }
    if let Some(from) = input.get("not_before") {
        let to = input["not_after"].as_i64().unwrap();
        asked = asked.holding(from.as_i64().unwrap(), to)?;
    }
    if let Some(named) = input.get("purposes") {
        let named: Vec<Purpose> = named.as_array().unwrap().iter().map(purpose).collect();
        asked = asked.for_purposes(&named);
    }
    if let Some(named) = input.get("algorithm") {
        asked = asked.signed_under(algorithm(named));
    }
    Ok(asked)
}

/// The purpose a case names.
fn purpose(named: &Value) -> Purpose {
    match text(named) {
        "server" => Purpose::Server,
        "client" => Purpose::Client,
        other => panic!("{other} is no purpose"),
    }
}

/// The network a case names, its address by its text, and its first bits.
fn network(written: &Value) -> Result<Network, MadeError> {
    let address = text(&written["address"]).parse().unwrap();
    Network::new(
        address,
        written["bits"].as_u64().unwrap().try_into().unwrap(),
    )
}

/// What `x509/issue/` answers, as [`make`] does of a certificate its own
/// key signed. It is a chain of itself to the authority alone.
pub(super) fn issue(input: &Value, expected: &Value) -> Result<Value, &'static str> {
    let asked = asked(input).map_err(|error| error.kind())?;
    let roots = [Certificate::read(&bytes(&input["authority"])).unwrap()];
    let key = jwk(&input["authority_key"])?.private().unwrap().clone();
    let certified = PublicKey::from_spki(&bytes(&input["key"])).unwrap();
    let signer = seeded();
    let authority = Authority::new(&roots[0], &key).map_err(|error| error.kind())?;
    let issued = lunarlight_testkit::poll_once(authority.issue(&signer, &asked, &certified));
    let made = match issued {
        std::task::Poll::Ready(made) => made.map_err(|error| error.kind())?,
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    };
    assert_eq!(made.key(), &certified);
    let now = jiff::Timestamp::from_second(made.not_before()).unwrap();
    let verifier = RustCrypto::verifying();
    // It is checked at its own first second, which may be before the
    // authority's.
    let check = Check::new(&roots, now).ignoring_the_roots_dates();
    let checked =
        lunarlight_testkit::poll_once(check.verify(&verifier, std::slice::from_ref(&made)));
    assert_eq!(checked, std::task::Poll::Ready(Ok(())));
    Ok(signed(&made, roots[0].key(), expected))
}

/// The signed part of `made`, and its signature where `expected` names one,
/// once it reads back as it was made and its signature is by `public` over
/// its signed part alone.
fn signed(made: &Certificate, public: &PublicKey, expected: &Value) -> Value {
    let signer = seeded();
    assert_eq!(Certificate::read(made.der()).as_ref(), Ok(made));
    let mut whole = Reader::new(der::whole(made.der(), Tag::SEQUENCE).unwrap());
    let part = whole.any().unwrap().encoded();
    whole.element(Tag::SEQUENCE).unwrap();
    let written = der::bits(whole.element(Tag::BIT_STRING).unwrap()).unwrap();
    let algorithm = made.signed_with(public).unwrap();
    let signature = match public.kind() {
        KeyKind::Ec(curve) => curve.signature_from_der(written).unwrap(),
        _ => written.to_vec(),
    };
    let holds = |message: &[u8]| signer.verified(algorithm, public.into(), message, &signature);
    assert_eq!(holds(part), Ok(true));
    assert_eq!(holds(b"another message"), Ok(false));
    let shown = (expected["ok"]["signature"] != Value::Null).then(|| encode_base64(written));
    json!({ "signed": encode_base64(part), "signature": shown })
}

/// What `pkcs12/` answers, held to the floor unless the case says
/// `below_floor`.
pub(super) fn pkcs12(input: &Value) -> Result<Value, &'static str> {
    let certificate = Certificate::read(&bytes(&input["certificate"])).unwrap();
    let key = PrivateKey::from_pkcs8(Secret::new(bytes(&input["key"]))).unwrap();
    let password = Secret::new(text(&input["password"]).to_owned());
    let mut bundling = Bundling::new(&password);
    if let Some(name) = input.get("name") {
        bundling = bundling.named(text(name));
    }
    if let Some(iterations) = input.get("iterations") {
        bundling = bundling.iterated(u32::try_from(iterations.as_u64().unwrap()).unwrap());
    }
    match input.get("below_floor") {
        Some(Value::Bool(true)) => bundling = bundling.below_floor(),
        None => {}
        Some(other) => panic!("below_floor is true where it is given, not {other}"),
    }
    let bundle = pure(unhex(&input["drawn"]))
        .bundled(&certificate, &key, &bundling)
        .map_err(|error| error.kind())?;
    Ok(json!(encode_base64(bundle.expose())))
}

/// What `pkcs12-read/` answers.
pub(super) fn unbundled(input: &Value) -> Result<Value, &'static str> {
    let bundle = Secret::new(bytes(&input["bundle"]));
    let password = Secret::new(text(&input["password"]).to_owned());
    let old = [
        OldAlgorithm::Sha1,
        OldAlgorithm::TripleDes,
        OldAlgorithm::Rc2,
    ];
    let allowed: Vec<OldAlgorithm> = input
        .get("allowed")
        .map(|named| named.as_array().unwrap().as_slice())
        .unwrap_or_default()
        .iter()
        .map(|named| *old.iter().find(|old| *named == old.name()).unwrap())
        .collect();
    let mut unbundling = Unbundling::new(&password).allowing(&allowed);
    if let Some(iterations) = input.get("iterations") {
        unbundling = unbundling.within(u32::try_from(iterations.as_u64().unwrap()).unwrap());
    }
    let read = seeded()
        .unbundled(&bundle, &unbundling)
        .map_err(|error| error.kind())?;
    let key = read
        .key()
        .map(|key| encode_base64(key.pkcs8_der().expose()));
    let certificates = read.certificates().iter();
    let certificates: Vec<String> = certificates.map(|held| encode_base64(held.der())).collect();
    Ok(json!({ "key": key, "certificates": certificates }))
}
