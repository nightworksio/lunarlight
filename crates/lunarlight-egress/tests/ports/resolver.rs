//! Every form a resolver is handed over in.

use std::net::IpAddr;
use std::sync::Arc;

use lunarlight_egress::{DynResolver, Egress, Outward, Policy, Resolver, ResolverError};
use lunarlight_testkit::{FakeResolver, answered};

use crate::shared::{OUT_V4, at, ip};

/// A component as one is written: generic over the port.
async fn looked_up(resolver: impl Resolver) -> Result<Vec<IpAddr>, ResolverError> {
    resolver.addresses("api.out-there").await
}

#[test]
fn an_erased_a_borrowed_an_owned_and_a_shared_resolver_answer_as_the_one_they_hold() {
    let resolver = Arc::new(at(&[OUT_V4]));
    let borrowed: &dyn DynResolver = &*resolver;
    let owned: Box<dyn DynResolver + '_> = Box::new(&*resolver);
    let sendable: Box<dyn DynResolver + Send + '_> = Box::new(&*resolver);
    let shared: Arc<dyn DynResolver + Send> = Arc::clone(&resolver) as _;
    let found = Ok(vec![ip(OUT_V4)]);
    assert_eq!(answered(looked_up(borrowed)).unwrap(), found);
    assert_eq!(answered(looked_up(owned)).unwrap(), found);
    assert_eq!(answered(looked_up(sendable)).unwrap(), found);
    assert_eq!(answered(looked_up(shared)).unwrap(), found);
    assert_eq!(resolver.asked(), ["api.out-there"; 4]);
}

/// As its resolver says that says nothing of it, whatever the policy leaves
/// unchecked.
#[test]
fn a_client_can_check_names_where_its_resolver_looks_them_up() {
    let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
    assert!(Egress::new((), FakeResolver::default(), policy).can_check_names());
}

#[test]
fn a_failed_lookup_says_why() {
    let resolver = FakeResolver::default().failing("api.out-there", "no such host");
    let failed = answered(looked_up(resolver)).unwrap().unwrap_err();
    assert_eq!(
        failed.to_string(),
        "its name could not be looked up: no such host"
    );
}
