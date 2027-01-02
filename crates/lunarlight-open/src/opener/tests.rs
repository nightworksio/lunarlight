use lunarlight_said::Says as _;

use super::*;

/// The page the tests open.
fn page() -> Page {
    Page::new("http://127.0.0.1:8080/?a=1&b=2").unwrap()
}

/// What opens a page on `platform` in an environment of `variables`.
fn opening(platform: Platform, variables: &[(&str, &str)]) -> Result<Opener, OpenError> {
    opener(platform, |name| {
        let set = variables.iter().find(|(set, _)| *set == name);
        set.map(|(_, value)| OsString::from(value))
    })
}

/// The opener `program`, with `before` written before the address.
fn made(program: &str, before: &'static [&'static str]) -> Opener {
    (program.into(), before)
}

#[test]
fn each_platform_has_an_opener_of_its_own_and_none_is_a_shell() {
    let mac = opening(Platform::Mac, &[]);
    assert_eq!(mac, Ok(made("/usr/bin/open", &[])));
    let handler = &["url.dll,FileProtocolHandler"];
    assert_eq!(
        opening(Platform::Windows, &[]),
        Ok(made(r"C:\Windows\System32\rundll32.exe", handler))
    );
    assert_eq!(
        opening(Platform::Windows, &[("SystemRoot", r"D:\Win")]),
        Ok(made(r"D:\Win\System32\rundll32.exe", handler))
    );
    for display in ["DISPLAY", "WAYLAND_DISPLAY"] {
        assert_eq!(
            opening(Platform::Desktop, &[(display, ":0")]),
            Ok(made("xdg-open", &[])),
            "{display}"
        );
    }
}

#[test]
fn there_is_no_browser_over_ssh_or_with_no_display() {
    let everywhere = [Platform::Mac, Platform::Windows, Platform::Desktop];
    for platform in everywhere {
        for name in ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"] {
            let variables = [("DISPLAY", ":0"), (name, "198.51.100.7 52341")];
            assert_eq!(opening(platform, &variables), Err(OpenError::Remote));
        }
    }
    // A variable that is set to nothing says nothing.
    let bare = [("DISPLAY", ""), ("SSH_TTY", "")];
    assert_eq!(opening(Platform::Desktop, &[]), Err(OpenError::NoDisplay));
    assert_eq!(opening(Platform::Desktop, &bare), Err(OpenError::NoDisplay));
}

/// Set for the run of this test's own program that calls [`open`].
const INSIDE: &str = "LUNARLIGHT_OPEN_INSIDE";

/// Runs itself again as a command reached over SSH, since a test that
/// changed its own environment would change every other test's, and one that
/// opened a page would open a browser.
#[test]
fn a_command_reached_over_ssh_opens_nothing() {
    if variable(INSIDE).is_some() {
        assert_eq!(open(&page()), Err(OpenError::Remote));
        return;
    }
    let ran = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "opener::tests::a_command_reached_over_ssh_opens_nothing",
        ])
        .env(INSIDE, "1")
        .env("SSH_TTY", "/dev/pts/0")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

#[test]
fn a_machine_without_the_opener_has_none() {
    let none = ran("lunarlight-no-such-opener".as_ref(), &[], &page(), WAITS);
    assert_eq!(none, Err(OpenError::NoOpener));
}

/// Openers of the tests' own: the shell of a Unix machine, which is handed
/// the page's address as its first argument and reads it as no command.
#[cfg(unix)]
mod run {
    use std::time::Instant;

    use super::*;

    /// How a shell that runs `script` went, waited for `waits`.
    fn shell(script: &str, waits: Duration) -> Result<(), OpenError> {
        ran(
            "/bin/sh".as_ref(),
            &["-c", script, "opener"],
            &page(),
            waits,
        )
    }

    #[test]
    fn the_address_is_one_argument_whatever_it_holds() {
        let same = r#"test "$#" = 1 && test "$1" = 'http://127.0.0.1:8080/?a=1&b=2'"#;
        assert_eq!(shell(same, WAITS), Ok(()));
    }

    #[test]
    fn an_opener_says_how_it_went() {
        assert_eq!(shell("exit 0", WAITS), Ok(()));
        assert_eq!(shell("exit 3", WAITS), Err(OpenError::NoOpener));
        assert_eq!(shell("exit 4", WAITS), Err(OpenError::Failed));
        assert_eq!(shell("kill -9 $$", WAITS), Err(OpenError::Failed));
        // A directory is there, and is no program.
        let unstarted = ran(env!("CARGO_MANIFEST_DIR").as_ref(), &[], &page(), WAITS);
        assert_eq!(unstarted, Err(OpenError::Failed));
    }

    /// A shell started to run `script`, as `ran` starts an opener.
    fn started(script: &str) -> Child {
        Command::new("/bin/sh")
            .args(["-c", script])
            .stdin(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn an_opener_no_thread_waits_for_is_looked_at_until_the_wait_is_over() {
        let mut ended = started("exit 3");
        let looked = looked_at(&mut ended, WAITS);
        assert_eq!(settled(looked), Err(OpenError::NoOpener));
        let mut done = started("exit 0");
        assert_eq!(settled(looked_at(&mut done, WAITS)), Ok(()));
        let began = Instant::now();
        let mut running = started("exec sleep 5");
        let looked = looked_at(&mut running, Duration::from_millis(50));
        assert!(matches!(looked, Err(RecvTimeoutError::Timeout)));
        assert!(began.elapsed() < Duration::from_secs(4));
        running.kill().unwrap();
        running.wait().unwrap();
        // The thread that would wait was never started, so what it takes the
        // opener by, and would tell through, is gone.
        let (hand, handed) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        drop((handed, tell));
        let looked = waited(&hand, &told, started("exit 3"), WAITS);
        assert_eq!(settled(looked), Err(OpenError::NoOpener));
    }

    #[test]
    fn an_opener_that_became_the_browser_is_not_waited_for() {
        // Time is the point: an opener waited for answers as well. The one
        // left running sleeps twice the bound held to, which no busy runner
        // comes near.
        let began = Instant::now();
        let opened = shell("exec sleep 60", Duration::from_millis(50));
        assert_eq!(opened, Ok(()));
        assert!(began.elapsed() < Duration::from_secs(30));
    }
}

#[test]
fn an_opener_nobody_could_wait_for_failed_and_one_still_running_opened() {
    assert_eq!(
        settled(Err(RecvTimeoutError::Disconnected)),
        Err(OpenError::Failed)
    );
    assert_eq!(settled(Err(RecvTimeoutError::Timeout)), Ok(()));
    let unread = io::Error::other("no status");
    assert_eq!(settled(Ok(Err(unread))), Err(OpenError::Failed));
}

#[test]
fn each_reason_has_its_kind_and_its_sentence() {
    for (none, kind, why) in [
        (OpenError::Remote, "remote", "this runs over SSH"),
        (
            OpenError::NoDisplay,
            "no_display",
            "this machine has no display",
        ),
        (
            OpenError::NoOpener,
            "no_opener",
            "this machine has none that is known",
        ),
        (
            OpenError::Failed,
            "failed",
            "the one that was asked did not",
        ),
    ] {
        assert_eq!(none.kind(), kind);
        assert_eq!(none.to_string(), format!("No browser was opened, as {why}"));
        assert_eq!(none.said().id(), format!("open.browser.{kind}"));
    }
}
