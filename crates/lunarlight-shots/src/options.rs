//! What the command is asked: its arguments read into a plan, a browser
//! and where the files go.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use lunarlight_browser::{Plan, Protocol, Wait};

use crate::browser::Kind;
use crate::endpoint::Endpoint;

/// Every option, each of which takes a value.
const NAMED: [&str; 14] = [
    "--out",
    "--browser",
    "--binary",
    "--endpoint",
    "--protocol",
    "--marker",
    "--viewport",
    "--scale",
    "--wait",
    "--settle",
    "--within",
    "--texts",
    "--most-texts",
    "--steps",
];

/// How the command is called.
pub const USAGE: &str = "\
usage: lunarlight-shots --out DIRECTORY [options] URL...

  --out DIRECTORY       where each PNG and manifest.json are written
  --browser NAME        chrome (the default), chromium, brave, edge or firefox
  --binary FILE         the browser's program, where the PATH holds none
  --endpoint ADDRESS    a browser that is running, at ws:// on this machine,
                        in place of one started here
  --protocol NAME       cdp or bidi, where the endpoint speaks another than
                        its browser's own
  --marker NAME         the attribute that marks an element (data-shot)
  --viewport WxH        the viewport, in CSS pixels (1280x800)
  --scale HUNDREDTHS    the device scale, in hundredths (100)
  --wait NAME           loaded (the default) or parsed
  --settle MILLISECONDS how long a page is left alone once it is there (0)
  --within MILLISECONDS how long a page may take as a whole (30000)
  --texts PIXELS        shoot each text that is marked with its name too, with
                        this much of what is around it
  --most-texts COUNT    how many marked texts a page may have (256)
  --steps FILE          what is done before the pages, as a sign-in is
";

/// What one call of the command is asked.
#[derive(Debug)]
#[non_exhaustive]
pub struct Options {
    /// The directory the files are written into.
    pub out: PathBuf,
    /// The browser that is started, or that the endpoint is.
    pub browser: Kind,
    /// The browser's program, where one is named.
    pub binary: Option<PathBuf>,
    /// The browser that is running already, where one is named.
    pub endpoint: Option<Endpoint>,
    /// The protocol the run speaks.
    pub protocol: Protocol,
    /// The file of the steps before the pages, where one is named.
    pub steps: Option<PathBuf>,
    /// The pages, and how each is shot, with no steps yet.
    pub plan: Plan,
}

impl Options {
    /// `arguments` read: the options, each once and with a value, and the
    /// pages' addresses, which are every other argument.
    ///
    /// # Errors
    ///
    /// What is wrong with them, in words that quote no address: an address
    /// may hold a token.
    pub fn read(arguments: &[String]) -> Result<Self, String> {
        let mut named: BTreeMap<&str, &str> = BTreeMap::new();
        let mut urls: Vec<&str> = Vec::new();
        let mut rest = arguments.iter();
        while let Some(argument) = rest.next() {
            if let Some(option) = NAMED
                .into_iter()
                .find(|option| *option == argument.as_str())
            {
                let value = rest
                    .next()
                    .ok_or_else(|| format!("{option} needs a value"))?;
                if named.insert(option, value.as_str()).is_some() {
                    return Err(format!("{option} is given twice"));
                }
            } else if argument.starts_with("--") {
                return Err("an argument is no option of this command".to_owned());
            } else {
                urls.push(argument.as_str());
            }
        }
        let out = named.get("--out").ok_or("--out names no directory")?;
        let browser = named
            .get("--browser")
            .map_or(Some(Kind::Chrome), |name| Kind::named(name));
        let browser = browser.ok_or("--browser is chrome, chromium, brave, edge or firefox")?;
        let endpoint = match named.get("--endpoint") {
            Some(text) => {
                Some(Endpoint::read(text).ok_or("--endpoint is no ws:// address on this machine")?)
            }
            None => None,
        };
        let protocol = match named.get("--protocol").copied() {
            None => browser.protocol(),
            Some("cdp") => Protocol::Cdp,
            Some("bidi") => Protocol::Bidi,
            Some(_) => return Err("--protocol is cdp or bidi".to_owned()),
        };
        if endpoint.is_none() && protocol != browser.protocol() {
            return Err(format!(
                "a {} started here speaks {} alone",
                browser.name(),
                browser.protocol().name()
            ));
        }
        if endpoint.is_some() && named.contains_key("--binary") {
            return Err("--binary and --endpoint are not given together".to_owned());
        }
        Ok(Self {
            out: PathBuf::from(out),
            browser,
            binary: named.get("--binary").map(PathBuf::from),
            endpoint,
            protocol,
            steps: named.get("--steps").map(PathBuf::from),
            plan: plan(&urls, &named)?,
        })
    }
}

/// `value` as a count, or `wrong` where it is none.
fn count<N: std::str::FromStr>(value: &str, wrong: &str) -> Result<N, String> {
    let digits = !value.is_empty() && value.bytes().all(|digit| digit.is_ascii_digit());
    digits
        .then(|| value.parse().ok())
        .flatten()
        .ok_or_else(|| wrong.to_owned())
}

/// The plan of the pages at `urls`, shot as `named` says.
fn plan(urls: &[&str], named: &BTreeMap<&str, &str>) -> Result<Plan, String> {
    let refused = |error: lunarlight_browser::Error| error.to_string();
    let mut plan = Plan::new(urls).map_err(refused)?;
    if let Some(marker) = named.get("--marker") {
        plan = plan.marker(marker).map_err(refused)?;
    }
    if let Some(viewport) = named.get("--viewport") {
        let wrong = "--viewport is a width and a height, as 1280x800";
        let (width, height) = viewport.split_once('x').ok_or(wrong)?;
        plan = plan
            .viewport(count(width, wrong)?, count(height, wrong)?)
            .map_err(refused)?;
    }
    if let Some(scale) = named.get("--scale") {
        plan = plan
            .scale(count(scale, "--scale is a number of hundredths")?)
            .map_err(refused)?;
    }
    if let Some(name) = named.get("--wait") {
        let wait = [Wait::Loaded, Wait::Parsed]
            .into_iter()
            .find(|wait| wait.name() == *name)
            .ok_or("--wait is loaded or parsed")?;
        plan = plan.wait(wait);
    }
    if let Some(settle) = named.get("--settle") {
        let wrong = "--settle is a number of milliseconds";
        plan = plan.settle(Duration::from_millis(count(settle, wrong)?));
    }
    if let Some(within) = named.get("--within") {
        let wrong = "--within is a number of milliseconds";
        plan = plan.within(Duration::from_millis(count(within, wrong)?));
    }
    if let Some(margin) = named.get("--texts") {
        let wrong = "--texts is a number of pixels";
        plan = plan.texts(count(margin, wrong)?).map_err(refused)?;
    }
    if let Some(most) = named.get("--most-texts") {
        plan = plan.most_texts(count(most, "--most-texts is a number of texts")?);
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(arguments: &[&str]) -> Result<Options, String> {
        let owned: Vec<String> = arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        Options::read(&owned)
    }

    fn refused(arguments: &[&str]) -> String {
        read(arguments).unwrap_err()
    }

    const URL: &str = "https://app.example/pricing?token=t-1";

    #[test]
    fn the_least_a_call_says_is_a_directory_and_a_page() {
        let options = read(&["--out", "shots", URL, "https://app.example/"]).unwrap();
        assert_eq!(options.out, PathBuf::from("shots"));
        assert_eq!(options.browser, Kind::Chrome);
        assert_eq!((options.binary, options.endpoint), (None, None));
        assert_eq!(options.protocol, Protocol::Cdp);
        let urls: Vec<&str> = options
            .plan
            .urls()
            .iter()
            .map(lunarlight_browser::Address::as_str)
            .collect();
        assert_eq!(urls, [URL, "https://app.example/"]);
        assert!(options.steps.is_none());
        let plain = Plan::new([URL, "https://app.example/"]).unwrap();
        assert_eq!(format!("{:?}", options.plan), format!("{plain:?}"));
    }

    #[test]
    fn every_option_is_read_into_the_plan_and_the_browser() {
        let options = read(&[
            URL,
            "--marker",
            "data-part",
            "--viewport",
            "390x844",
            "--scale",
            "250",
            "--wait",
            "parsed",
            "--settle",
            "150",
            "--within",
            "9000",
            "--texts",
            "20",
            "--most-texts",
            "900",
            "--steps",
            "in.json",
            "--browser",
            "firefox",
            "--binary",
            "/opt/firefox/firefox",
            "--out",
            "/tmp/out",
        ])
        .unwrap();
        let set = Plan::new([URL])
            .unwrap()
            .marker("data-part")
            .unwrap()
            .viewport(390, 844)
            .unwrap()
            .scale(250)
            .unwrap()
            .wait(Wait::Parsed)
            .settle(Duration::from_millis(150))
            .within(Duration::from_millis(9000))
            .texts(20)
            .unwrap()
            .most_texts(900);
        assert_eq!(format!("{:?}", options.plan), format!("{set:?}"));
        assert_eq!(options.steps, Some(PathBuf::from("in.json")));
        assert_eq!(options.browser, Kind::Firefox);
        assert_eq!(options.protocol, Protocol::Bidi);
        assert_eq!(options.binary, Some(PathBuf::from("/opt/firefox/firefox")));
        let loaded = read(&["--out", "o", "--wait", "loaded", URL]).unwrap();
        let plain = Plan::new([URL]).unwrap();
        assert_eq!(format!("{:?}", loaded.plan), format!("{plain:?}"));
    }

    #[test]
    fn an_endpoint_speaks_its_browsers_protocol_or_the_one_it_is_told() {
        let endpoint = "ws://127.0.0.1:9222/devtools/browser/guid-1";
        let options = read(&["--out", "o", "--endpoint", endpoint, URL]).unwrap();
        assert_eq!(options.endpoint, Endpoint::read(endpoint));
        assert_eq!(options.protocol, Protocol::Cdp);
        let told = read(&[
            "--out",
            "o",
            "--endpoint",
            endpoint,
            "--protocol",
            "bidi",
            URL,
        ]);
        assert_eq!(told.unwrap().protocol, Protocol::Bidi);
        let firefox = ["--out", "o", "--endpoint", endpoint, "--browser", "firefox"];
        assert_eq!(
            read(&[&firefox[..], &[URL][..]].concat()).unwrap().protocol,
            Protocol::Bidi
        );
        let told = read(&[&firefox[..], &["--protocol", "cdp", URL][..]].concat());
        assert_eq!(told.unwrap().protocol, Protocol::Cdp);
        let same = read(&["--out", "o", "--protocol", "cdp", URL]).unwrap();
        assert_eq!(same.protocol, Protocol::Cdp);
    }

    #[test]
    fn what_is_wrong_with_the_call_is_said_without_an_address() {
        let endpoint = "ws://127.0.0.1:9222/devtools/browser/guid-1";
        for (arguments, said) in [
            (&[URL][..], "--out names no directory"),
            (&["--out"][..], "--out needs a value"),
            (
                &["--out", "o", "--out", "p", URL][..],
                "--out is given twice",
            ),
            (
                &["--out", "o", "--headless", URL][..],
                "an argument is no option of this command",
            ),
            (&["--out", "o"][..], "the plan names no page"),
            (
                &["--out", "o", "file:///etc/passwd"][..],
                "the page's address is no http or https URL a run takes, at page 0",
            ),
            (
                &["--out", "o", "--browser", "safari", URL][..],
                "--browser is chrome, chromium, brave, edge or firefox",
            ),
            (
                &["--out", "o", "--endpoint", "ws://10.0.0.7:9222/", URL][..],
                "--endpoint is no ws:// address on this machine",
            ),
            (
                &["--out", "o", "--protocol", "http", URL][..],
                "--protocol is cdp or bidi",
            ),
            (
                &["--out", "o", "--protocol", "bidi", URL][..],
                "a chrome started here speaks cdp alone",
            ),
            (
                &[
                    "--out",
                    "o",
                    "--browser",
                    "firefox",
                    "--protocol",
                    "cdp",
                    URL,
                ][..],
                "a firefox started here speaks bidi alone",
            ),
            (
                &["--out", "o", "--endpoint", endpoint, "--binary", "b", URL][..],
                "--binary and --endpoint are not given together",
            ),
        ] {
            assert_eq!(refused(arguments), said);
        }
    }

    #[test]
    fn what_is_wrong_with_the_plan_is_said_as_the_option_it_is_of() {
        for (arguments, said) in [
            (
                &["--out", "o", "--marker", "Data", URL][..],
                "the marker is no attribute name a run takes",
            ),
            (
                &["--out", "o", "--viewport", "1280", URL][..],
                "--viewport is a width and a height, as 1280x800",
            ),
            (
                &["--out", "o", "--viewport", "ax800", URL][..],
                "--viewport is a width and a height, as 1280x800",
            ),
            (
                &["--out", "o", "--viewport", "1280x", URL][..],
                "--viewport is a width and a height, as 1280x800",
            ),
            (
                &["--out", "o", "--viewport", "0x800", URL][..],
                "the viewport has a side a run does not take",
            ),
            (
                &["--out", "o", "--scale", "+100", URL][..],
                "--scale is a number of hundredths",
            ),
            (
                &["--out", "o", "--scale", "9", URL][..],
                "the device scale is outside what a run takes",
            ),
            (
                &["--out", "o", "--wait", "idle", URL][..],
                "--wait is loaded or parsed",
            ),
            (
                &["--out", "o", "--settle", "soon", URL][..],
                "--settle is a number of milliseconds",
            ),
            (
                &["--out", "o", "--within", "", URL][..],
                "--within is a number of milliseconds",
            ),
            (
                &["--out", "o", "--within", "99999999999999999999999", URL][..],
                "--within is a number of milliseconds",
            ),
            (
                &["--out", "o", "--texts", "yes", URL][..],
                "--texts is a number of pixels",
            ),
            (
                &["--out", "o", "--texts", "1025", URL][..],
                "the margin around a text is wider than a run takes",
            ),
            (
                &["--out", "o", "--most-texts", "-1", URL][..],
                "--most-texts is a number of texts",
            ),
        ] {
            assert_eq!(refused(arguments), said);
        }
    }

    #[test]
    fn the_usage_names_every_option() {
        assert!(USAGE.starts_with("usage: lunarlight-shots --out DIRECTORY"));
        for option in NAMED {
            assert!(USAGE.contains(&format!("\n  {option} ")), "{option}");
        }
    }
}
