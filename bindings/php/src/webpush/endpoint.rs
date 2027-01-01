//! `Lunarlight\WebPush\Endpoint`, the push service's URL a browser handed
//! out, and `Subscription`, the endpoint and the keys a push to it is sealed
//! for.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{PushService, WebPushError};
use crate::crypto::{Subscription as Keys, text};
use crate::php::lossy;
use crate::secret::Secret;
use crate::thrown::never_made;

/// The URL a push service gave a browser for one subscription, which the
/// application posts each push to. Anyone who holds it can push to that
/// browser, so it leaves through `expose()` alone, and a dump shows its
/// origin and its host.
#[php_class]
#[php(name = "Lunarlight\\WebPush\\Endpoint")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Endpoint(lunarlight_webpush::Endpoint);

#[php_impl]
impl Endpoint {
    /// The most bytes of an endpoint.
    const MOST_BYTES: usize = lunarlight_webpush::MOST_ENDPOINT_BYTES;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The endpoint `text`, as a browser's `PushSubscription` writes it.
    ///
    /// # Errors
    ///
    /// A `WebPushError` of `Reason::Endpoint` where it is longer than
    /// `Endpoint::MOST_BYTES`, or is not an `https` URL with a host,
    /// without a login or a fragment, of printable ASCII.
    #[php(sensitive(text))]
    pub fn of(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let endpoint = lunarlight_webpush::Endpoint::new(&lossy(text));
        endpoint.map(Self).map_err(WebPushError::thrown)
    }

    /// The push service's origin, which a VAPID token names: the scheme and
    /// the host in lower case, and the port where it is not 443.
    #[php(getter)]
    pub fn get_origin(&self) -> String {
        self.0.origin()
    }

    /// The push service's host, in lower case, for the application that
    /// posts to the services it knows alone.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.0.host()
    }

    /// The push service it is at, by its host, at the port of `https`, or
    /// `null` where it is at none that is known.
    #[php(getter)]
    pub fn get_service(&self) -> Option<PushService> {
        PushService::try_from(self.0.service()?.name()).ok()
    }

    /// The endpoint as it was given, to store or to send to.
    pub fn expose(&self) -> String {
        self.0.expose().to_owned()
    }
}

/// One browser's push subscription: the endpoint its push service gave it,
/// and its keys, the `p256dh` point a push is sealed for and the `auth`
/// secret mixed into the seal. Both are reached through a method, and a
/// dump shows neither.
#[php_class]
#[php(name = "Lunarlight\\WebPush\\Subscription")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Subscription(pub(super) lunarlight_webpush::Subscription);

#[php_impl]
impl Subscription {
    /// The most bytes of a subscription's JSON.
    const MOST_BYTES: usize = lunarlight_webpush::MOST_SUBSCRIPTION_BYTES;

    /// The subscription of `endpoint` and `keys`.
    pub fn __construct(endpoint: &Endpoint, keys: &Keys) -> Self {
        Self(lunarlight_webpush::Subscription::new(
            endpoint.0.clone(),
            keys.0.clone(),
        ))
    }

    /// The subscription of the three values a browser's `PushSubscription`
    /// hands out: the endpoint, and the keys `p256dh` and `auth` in
    /// base64url, each read without its padding where it was written with
    /// it.
    ///
    /// # Errors
    ///
    /// A `WebPushError` of `Reason::Endpoint` where the endpoint is not one,
    /// and then of `Reason::Keys` where `p256dh` is not an uncompressed
    /// point or `auth` not 16 bytes, each in base64url.
    #[php(name = "fromBase64url", sensitive(endpoint, p256dh, auth))]
    pub fn from_base64url(
        endpoint: BinarySlice<u8>,
        p256dh: BinarySlice<u8>,
        auth: &Secret,
    ) -> Result<Self, PhpException> {
        let (endpoint, p256dh) = (lossy(endpoint), lossy(p256dh));
        let read =
            lunarlight_webpush::Subscription::from_base64url(&endpoint, &p256dh, &text(auth));
        read.map(Self).map_err(WebPushError::thrown)
    }

    /// The subscription a browser's `PushSubscription.toJSON()` writes: an
    /// object whose `endpoint` is the endpoint and whose `keys` hold `p256dh`
    /// and `auth`. Every other member is passed over, and the secret is held
    /// under the name `auth`.
    ///
    /// # Errors
    ///
    /// A `WebPushError` of `Reason::Subscription` where the JSON is longer
    /// than `Subscription::MOST_BYTES`, is not an object, or has no
    /// `endpoint`, `keys.p256dh` or `keys.auth` as text, and then those of
    /// `fromBase64url()`.
    #[php(name = "fromJson", sensitive(json))]
    pub fn from_json(json: BinarySlice<u8>) -> Result<Self, PhpException> {
        let read = lunarlight_webpush::Subscription::from_json(json.into());
        read.map(Self).map_err(WebPushError::thrown)
    }

    /// The same subscription, where its endpoint is at a push service
    /// browsers subscribe through, as `Endpoint::$service` says. An endpoint
    /// comes from a stranger, and the application posts to it for as long as
    /// the subscription lives, so one at any other host is refused before it
    /// is stored.
    ///
    /// # Errors
    ///
    /// A `WebPushError` of `Reason::Service` where the endpoint is at no push
    /// service that is known.
    pub fn known(&self) -> Result<Self, PhpException> {
        let known = self.0.clone().known();
        known.map(Self).map_err(WebPushError::thrown)
    }

    /// Where the browser takes its pushes.
    pub fn endpoint(&self) -> Endpoint {
        Endpoint(self.0.endpoint().clone())
    }

    /// The keys a push to it is sealed for.
    pub fn keys(&self) -> Keys {
        Keys(self.0.keys().clone())
    }
}
