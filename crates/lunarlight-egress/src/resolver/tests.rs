use super::*;
use crate::testing::{OUT_V4, Standing, ip, now};

/// A component as one is written: generic over the port.
async fn looked_up(resolver: impl Resolver) -> Result<Vec<IpAddr>, Unresolved> {
    resolver.addresses("api.example").await
}

#[test]
fn an_erased_a_borrowed_an_owned_and_a_shared_resolver_answer_as_the_one_they_hold() {
    let standing = Arc::new(Standing::at(&[OUT_V4]));
    let borrowed: &dyn DynResolver = &*standing;
    let owned: Box<dyn DynResolver + '_> = Box::new(&*standing);
    let sendable: Box<dyn DynResolver + Send + '_> = Box::new(&*standing);
    let shared: Arc<dyn DynResolver + Send> = Arc::clone(&standing) as _;
    let found = Ok(vec![ip(OUT_V4)]);
    assert_eq!(now(looked_up(borrowed)), found);
    assert_eq!(now(looked_up(owned)), found);
    assert_eq!(now(looked_up(sendable)), found);
    assert_eq!(now(looked_up(shared)), found);
    assert_eq!(standing.asked(), ["api.example"; 4]);
}

#[test]
fn a_failed_lookup_says_why() {
    let failed = now(looked_up(Standing::failing("no such host"))).unwrap_err();
    assert_eq!(
        failed.to_string(),
        "its name could not be looked up: no such host"
    );
}
