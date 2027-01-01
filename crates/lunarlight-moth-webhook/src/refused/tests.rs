use lunarlight_webhook::SeenError;

use super::*;

#[test]
fn a_delivery_not_verified_is_answered_by_why_and_says_it_in_its_log_alone() {
    for (refused, status) in [
        (Refused::WrongSignature, 403),
        (Refused::Replayed, 403),
        (Refused::NoKey, 500),
        (Refused::UnusableKey, 500),
        (Refused::Unaddressed, 500),
        (
            Refused::Unkept {
                reason: SeenError::new("down"),
            },
            503,
        ),
    ] {
        let unverified = Unverified::from(refused.clone());
        assert_eq!(unverified.refused(), &refused);
        assert_eq!(unverified.kind(), "unverified");
        assert_eq!(unverified.status().as_u16(), status, "{unverified:?}");
        let refusal = Refusal::from(unverified);
        assert_eq!(refusal.kind(), "unverified");
        assert_eq!(refusal.status().as_u16(), status);
        assert_eq!(
            refusal.to_string(),
            "the request is not a delivery the route's webhook verifies"
        );
        let Refusal::Feature { refused: feature } = &refusal else {
            panic!("a delivery is refused as this crate's");
        };
        assert_eq!(feature.cause(), Some(refused.kind()));
        assert_eq!(
            feature.explanation(),
            [
                "A webhook delivery was refused.",
                "The request was not acted on.",
                "If the vendor sent it, have whoever runs the application check the webhook's keys and its store of deliveries.",
            ]
        );
        assert_eq!(feature.sentence(), Some(&messages::refused_unverified()));
    }
}
