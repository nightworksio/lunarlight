//! The browsers the command starts: what each is called, how it is
//! started headless on a profile of its own, and where it says it listens.

use std::ffi::OsString;
use std::path::Path;

use lunarlight_browser::Protocol;

use crate::endpoint::Endpoint;

/// The file a Chromium-family browser writes its port and its path into,
/// in its profile.
pub const ACTIVE_PORT: &str = "DevToolsActivePort";

/// What a Chromium-family browser writes before its address.
const DEVTOOLS: &str = "DevTools listening on ";

/// What Firefox writes before its address.
const BIDI: &str = "WebDriver BiDi listening on ";

/// A browser the command starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Google Chrome.
    Chrome,
    /// Chromium.
    Chromium,
    /// Brave, which is built on Chromium and driven as Chrome is.
    Brave,
    /// Microsoft Edge.
    Edge,
    /// Firefox.
    Firefox,
}

// `Kind::named`, the browser a name names, and `Kind::nearest`, the one a
// name that names none most likely meant.
lunarlight_named::named!(Kind);

impl Kind {
    /// Every browser, in the order they are written.
    pub const ALL: [Self; 5] = [
        Self::Chrome,
        Self::Chromium,
        Self::Brave,
        Self::Edge,
        Self::Firefox,
    ];

    /// The name `--browser` takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Chromium => "chromium",
            Self::Brave => "brave",
            Self::Edge => "edge",
            Self::Firefox => "firefox",
        }
    }

    /// The programs it is installed as, the first a PATH holds taken: the
    /// names Linux's packages give it, and the one it has on Windows.
    #[must_use]
    pub const fn programs(self) -> &'static [&'static str] {
        match self {
            Self::Chrome => &["google-chrome", "google-chrome-stable", "chrome"],
            Self::Chromium => &["chromium", "chromium-browser"],
            Self::Brave => &["brave-browser", "brave-browser-stable", "brave"],
            Self::Edge => &["microsoft-edge", "microsoft-edge-stable", "msedge"],
            Self::Firefox => &["firefox"],
        }
    }

    /// Its program within the app it is installed as on macOS, from the
    /// directory of applications that holds the app: macOS keeps an app's
    /// program off the PATH.
    #[must_use]
    pub const fn bundle(self) -> &'static str {
        match self {
            Self::Chrome => "Google Chrome.app/Contents/MacOS/Google Chrome",
            Self::Chromium => "Chromium.app/Contents/MacOS/Chromium",
            Self::Brave => "Brave Browser.app/Contents/MacOS/Brave Browser",
            Self::Edge => "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            Self::Firefox => "Firefox.app/Contents/MacOS/firefox",
        }
    }

    /// The protocol its own WebSocket speaks: the `DevTools` Protocol for
    /// the Chromium family, Brave among it, and `WebDriver` `BiDi` for Firefox.
    #[must_use]
    pub const fn protocol(self) -> Protocol {
        match self {
            Self::Chrome | Self::Chromium | Self::Brave | Self::Edge => Protocol::Cdp,
            Self::Firefox => Protocol::Bidi,
        }
    }

    /// What it is started with: headless, on the profile at `profile` and
    /// no other, listening on a port of the system's choosing, which is on
    /// this machine alone as each browser has it.
    #[must_use]
    pub fn arguments(self, profile: &Path) -> Vec<OsString> {
        let mut named = OsString::from(match self {
            Self::Chrome | Self::Chromium | Self::Brave | Self::Edge => "--user-data-dir=",
            Self::Firefox => "--profile=",
        });
        named.push(profile);
        let rest: &[&str] = match self {
            Self::Chrome | Self::Chromium | Self::Brave | Self::Edge => &[
                "--no-first-run",
                "--no-default-browser-check",
                // A page that is gone back to is loaded, as it is where a
                // browser has let go of it, and not shown as it was left.
                "--disable-back-forward-cache",
                "about:blank",
            ],
            Self::Firefox => &["--no-remote", "--new-instance"],
        };
        let mut arguments = vec![
            OsString::from("--headless"),
            OsString::from("--remote-debugging-port=0"),
            named,
        ];
        arguments.extend(rest.iter().map(|argument| OsString::from(*argument)));
        arguments
    }

    /// Where it listens, read from `port`, what its profile's
    /// [`ACTIVE_PORT`] holds, and from `log`, what it wrote of itself; or
    /// nothing where it has not said yet.
    ///
    /// The Chromium family writes the port on the file's first line and
    /// the path on its second, and the whole address in a line of its
    /// output. Firefox writes its address in a line of its output, and a
    /// run begins its session at `/session` there. A line of output counts
    /// once it has ended, so one still being written is not read short.
    #[must_use]
    pub fn endpoint(self, port: Option<&str>, log: &str) -> Option<Endpoint> {
        let address = match self {
            Self::Chrome | Self::Chromium | Self::Brave | Self::Edge => port
                .and_then(|file| file.split_once('\n'))
                .map(|(port, path)| (port.trim(), path.trim()))
                .filter(|(_, path)| path.starts_with('/'))
                .map(|(port, path)| format!("ws://127.0.0.1:{port}{path}"))
                .or_else(|| said(log, DEVTOOLS).map(str::to_owned)),
            Self::Firefox => said(log, BIDI).map(|address| format!("{address}/session")),
        };
        address.and_then(|address| Endpoint::read(&address))
    }
}

/// What follows `before` in the first ended line of `log` that holds it.
fn said<'a>(log: &'a str, before: &str) -> Option<&'a str> {
    log.split_inclusive('\n')
        .filter_map(|line| line.strip_suffix('\n'))
        .find_map(|line| line.split_once(before))
        .map(|(_, address)| address.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_browser_has_its_name_its_programs_and_its_protocol() {
        let names: Vec<&str> = Kind::ALL.into_iter().map(Kind::name).collect();
        assert_eq!(names, ["chrome", "chromium", "brave", "edge", "firefox"]);
        for kind in Kind::ALL {
            assert_eq!(Kind::named(kind.name()), Some(kind));
            assert!(!kind.programs().is_empty(), "{kind:?}");
        }
        assert_eq!(Kind::named("safari"), None);
        assert_eq!(Kind::nearest("firefx"), Some(Kind::Firefox));
        assert_eq!(Kind::nearest("safari"), None);
        assert_eq!(Kind::Chrome.programs()[0], "google-chrome");
        assert_eq!(Kind::Chromium.programs(), ["chromium", "chromium-browser"]);
        assert_eq!(
            Kind::Brave.programs(),
            ["brave-browser", "brave-browser-stable", "brave"]
        );
        assert_eq!(Kind::nearest("brve"), Some(Kind::Brave));
        assert_eq!(Kind::Edge.programs()[2], "msedge");
        assert_eq!(Kind::Firefox.programs(), ["firefox"]);
        let bundles: Vec<&str> = Kind::ALL.into_iter().map(Kind::bundle).collect();
        assert_eq!(
            bundles,
            [
                "Google Chrome.app/Contents/MacOS/Google Chrome",
                "Chromium.app/Contents/MacOS/Chromium",
                "Brave Browser.app/Contents/MacOS/Brave Browser",
                "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                "Firefox.app/Contents/MacOS/firefox",
            ]
        );
        let protocols: Vec<Protocol> = Kind::ALL.into_iter().map(Kind::protocol).collect();
        assert_eq!(
            protocols,
            [
                Protocol::Cdp,
                Protocol::Cdp,
                Protocol::Cdp,
                Protocol::Cdp,
                Protocol::Bidi
            ]
        );
    }

    #[test]
    fn each_browser_is_started_headless_on_the_profile_it_is_given() {
        let profile = Path::new("/tmp/fresh");
        for kind in [Kind::Chrome, Kind::Chromium, Kind::Brave, Kind::Edge] {
            assert_eq!(
                kind.arguments(profile),
                [
                    "--headless",
                    "--remote-debugging-port=0",
                    "--user-data-dir=/tmp/fresh",
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--disable-back-forward-cache",
                    "about:blank"
                ]
            );
        }
        assert_eq!(
            Kind::Firefox.arguments(profile),
            [
                "--headless",
                "--remote-debugging-port=0",
                "--profile=/tmp/fresh",
                "--no-remote",
                "--new-instance"
            ]
        );
    }

    #[test]
    fn a_chromium_says_where_it_listens_in_its_profile_or_its_output() {
        let read = |port: Option<&str>, log: &str| {
            Kind::Chrome
                .endpoint(port, log)
                .map(|endpoint| endpoint.as_str().to_owned())
        };
        let file = "41327\n/devtools/browser/guid-1";
        let address = "ws://127.0.0.1:41327/devtools/browser/guid-1";
        assert_eq!(read(Some(file), "").as_deref(), Some(address));
        assert_eq!(
            read(Some("41327\r\n/devtools/browser/guid-1\n"), "").as_deref(),
            Some(address)
        );
        let log = "[1:1] warming up\nDevTools listening on ws://127.0.0.1:9/devtools/browser/g\n";
        assert_eq!(
            read(None, log).as_deref(),
            Some("ws://127.0.0.1:9/devtools/browser/g")
        );
        assert_eq!(read(Some(file), log).as_deref(), Some(address));
        // A file with its port alone is still being written, and so is a
        // line that has not ended.
        assert_eq!(
            read(Some("41327"), log).as_deref(),
            Some("ws://127.0.0.1:9/devtools/browser/g")
        );
        assert_eq!(read(Some("41327"), ""), None);
        assert_eq!(read(Some("41327\n"), ""), None);
        assert_eq!(read(Some("41327\ndevtools"), ""), None);
        assert_eq!(
            read(None, "DevTools listening on ws://127.0.0.1:9/devtools"),
            None
        );
        assert_eq!(read(Some("port\n/devtools"), ""), None);
        assert_eq!(
            read(None, "DevTools listening on ws://10.0.0.7:9/devtools\n"),
            None
        );
        assert_eq!(
            read(None, "WebDriver BiDi listening on ws://127.0.0.1:9\n"),
            None
        );
        assert_eq!(
            Kind::Edge.endpoint(Some(file), "").unwrap().as_str(),
            address
        );
        assert_eq!(
            Kind::Chromium.endpoint(Some(file), "").unwrap().as_str(),
            address
        );
        assert_eq!(
            Kind::Brave.endpoint(Some(file), "").unwrap().as_str(),
            address
        );
    }

    #[test]
    fn firefox_says_where_it_listens_in_its_output() {
        let read = |port: Option<&str>, log: &str| {
            Kind::Firefox
                .endpoint(port, log)
                .map(|endpoint| endpoint.as_str().to_owned())
        };
        let log = "*** You are running in headless mode.\nWebDriver BiDi listening on ws://127.0.0.1:35317\n";
        assert_eq!(
            read(None, log).as_deref(),
            Some("ws://127.0.0.1:35317/session")
        );
        assert_eq!(
            read(None, "WebDriver BiDi listening on ws://127.0.0.1:35317"),
            None
        );
        assert_eq!(
            read(None, "DevTools listening on ws://127.0.0.1:9/devtools\n"),
            None
        );
        assert_eq!(read(Some("41327\n/devtools/browser/guid-1"), ""), None);
    }
}
