//! The push services browsers subscribe through, known by their hosts.

/// The push services a browser subscribes through, each with the hosts its
/// endpoints are at, as the twins read them from `tables.json`. A host
/// written with `*.` before it stands for every name under it, and for
/// none of its own.
pub const PUSH_SERVICES: [(PushService, &[&str]); 4] = [
    (PushService::Fcm, &["fcm.googleapis.com"]),
    (PushService::Mozilla, &["updates.push.services.mozilla.com"]),
    (PushService::Windows, &["*.notify.windows.com"]),
    (PushService::Apple, &["web.push.apple.com"]),
];

/// A push service that browsers subscribe through: each maker of a browser
/// runs its own, and an endpoint at any other host was not handed out by
/// a browser's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PushService {
    /// Firebase Cloud Messaging, which Chrome and the browsers built on
    /// Chromium subscribe through.
    Fcm,
    /// Mozilla's autopush, which Firefox subscribes through.
    Mozilla,
    /// The Windows Push Notification Services, which Edge subscribes
    /// through.
    Windows,
    /// Apple's push service, which Safari subscribes through.
    Apple,
}

impl PushService {
    /// The service's name, in `snake_case`: the same in every language, and
    /// the key `tables.json` lists its hosts under.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fcm => "fcm",
            Self::Mozilla => "mozilla",
            Self::Windows => "windows",
            Self::Apple => "apple",
        }
    }

    /// The service whose endpoints are at `host`, written in lower case as
    /// an endpoint's host is, or none.
    pub(crate) fn at(host: &str) -> Option<Self> {
        PUSH_SERVICES
            .iter()
            .find(|(_, hosts)| hosts.iter().any(|known| matches(known, host)))
            .map(|(service, _)| *service)
    }
}

/// Whether `host` is the host `known` writes, or a name under it where
/// `known` starts with `*.`.
fn matches(known: &str, host: &str) -> bool {
    match known.strip_prefix('*') {
        // The dot stays, so a label at least stands before it.
        Some(under) => host
            .strip_suffix(under)
            .is_some_and(|label| !label.is_empty()),
        None => host == known,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_is_known_by_its_hosts_and_no_other() {
        for (host, service) in [
            ("fcm.googleapis.com", Some(PushService::Fcm)),
            (
                "updates.push.services.mozilla.com",
                Some(PushService::Mozilla),
            ),
            ("wns2-par02p.notify.windows.com", Some(PushService::Windows)),
            ("a.b.notify.windows.com", Some(PushService::Windows)),
            ("web.push.apple.com", Some(PushService::Apple)),
            // The name a `*.` stands under is not one of its own.
            ("notify.windows.com", None),
            (".notify.windows.com", None),
            ("evilnotify.windows.com", None),
            ("fcm.googleapis.com.evil.example", None),
            ("evil.fcm.googleapis.com", None),
            ("push.example.net", None),
        ] {
            assert_eq!(PushService::at(host), service, "{host}");
        }
        let names: Vec<_> = PUSH_SERVICES
            .iter()
            .map(|(service, _)| service.name())
            .collect();
        assert_eq!(names, ["fcm", "mozilla", "windows", "apple"]);
    }
}
