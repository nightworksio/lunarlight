//! `Lunarlight\WebPush\PushService`, the push services browsers subscribe
//! through.

use ext_php_rs::prelude::*;

/// A push service that browsers subscribe through, by the name each has in
/// every language: each maker of a browser runs its own, and an endpoint at
/// any other host was not handed out by a browser's.
#[php_enum]
#[php(name = "Lunarlight\\WebPush\\PushService")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushService {
    /// Firebase Cloud Messaging, which Chrome and the browsers built on
    /// Chromium subscribe through.
    #[php(value = "fcm")]
    Fcm,
    /// Mozilla's autopush, which Firefox subscribes through.
    #[php(value = "mozilla")]
    Mozilla,
    /// The Windows Push Notification Services, which Edge subscribes
    /// through.
    #[php(value = "windows")]
    Windows,
    /// Apple's push service, which Safari subscribes through.
    #[php(value = "apple")]
    Apple,
}
