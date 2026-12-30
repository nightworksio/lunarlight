use super::*;

/// The consumers of a feature crate's queues, by name.
#[derive(Debug, PartialEq, Eq)]
struct Consumers(Vec<&'static str>);

impl Feature for Consumers {
    fn work(&self) -> Option<&'static str> {
        Some("the consumers of its queues")
    }
}

/// A part nothing is left to do of.
#[derive(Debug, PartialEq, Eq)]
struct Contract(u8);

impl Feature for Contract {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

#[test]
fn an_application_keeps_one_part_of_each_type() {
    let app = App::new(()).keep(Consumers(vec!["mail"])).keep(Contract(1));
    assert_eq!(app.feature(), Some(&Consumers(vec!["mail"])));
    assert_eq!(app.feature(), Some(&Contract(1)));
    let mut app = app.keep(Consumers(vec!["pages"]));
    assert_eq!(app.take_feature(), Some(Consumers(vec!["pages"])));
    assert_eq!(app.take_feature::<Consumers>(), None);
    assert_eq!(app.feature::<Consumers>(), None);
    assert_eq!(app.feature(), Some(&Contract(1)));
}

#[test]
fn what_an_application_keeps_is_kept_through_its_start() {
    let app = App::new(()).keep(Contract(2));
    let started = lunarlight_testkit::answered(app.start(Runs::everything()))
        .unwrap()
        .unwrap();
    assert_eq!(started.feature(), Some(&Contract(2)));
}

/// Why a host that runs `runs` does not start `app`, or nothing where it
/// does.
fn left(app: App<()>, runs: Runs) -> Option<String> {
    let refused = lunarlight_testkit::answered(app.start(runs))
        .unwrap()
        .err()?;
    assert_eq!(refused.kind(), "unrun");
    assert_eq!(refused.step(), None);
    assert!(std::error::Error::source(&refused).is_none());
    Some(refused.to_string())
}

#[test]
fn a_host_that_leaves_a_part_s_work_undone_refuses_to_start_the_application() {
    let app = || App::new(()).keep(Consumers(vec!["mail"])).keep(Contract(1));
    let refused = "the application keeps what its host does not run: the consumers of its queues";
    assert_eq!(left(app(), Runs::nothing()).as_deref(), Some(refused));
    assert_eq!(
        left(app(), Runs::nothing().jobs()).as_deref(),
        Some(refused)
    );
    let other = Runs::nothing().feature::<Contract>();
    assert_eq!(left(app(), other).as_deref(), Some(refused));
    let run = Runs::nothing().feature::<Consumers>();
    assert_eq!(left(app(), run), None);
    assert_eq!(left(app(), Runs::everything()), None);
    // A part with no work of its host's is left to any.
    assert_eq!(left(App::new(()).keep(Contract(1)), Runs::nothing()), None);
}

#[test]
fn no_step_of_an_application_its_host_leaves_undone_is_run() {
    let app = App::new(())
        .starting("never", async {
            Err::<(), _>(std::io::Error::other("the step was run"))
        })
        .keep(Consumers(Vec::new()));
    assert!(left(app, Runs::nothing()).is_some());
}

/// Work an application does once it has answered, here none.
struct Quiet;

impl crate::After for Quiet {
    fn after(&self, _: crate::Then) -> Option<lunarlight_port::Boxed<'static, ()>> {
        None
    }
}

#[test]
fn a_host_that_does_nothing_once_it_has_answered_refuses_an_application_that_does() {
    let app = || App::new(()).after(Quiet);
    let refused =
        "the application keeps what its host does not run: the work it does once it has answered";
    assert_eq!(left(app(), Runs::nothing()).as_deref(), Some(refused));
    assert_eq!(left(app(), Runs::nothing().afterwards()), None);
    assert_eq!(left(app(), Runs::everything()), None);
    assert_eq!(left(App::new(()), Runs::nothing()), None);
}

#[cfg(feature = "schedule")]
#[test]
fn a_host_that_fires_no_job_refuses_an_application_that_has_one() {
    let app = || {
        let nightly = lunarlight_testkit::schedule::utc("0 3 * * *").unwrap();
        let app = App::new(()).keep(Consumers(Vec::new()));
        app.schedule("sweep", nightly, |_, _| async {
            Ok::<_, std::io::Error>(())
        })
        .unwrap()
    };
    assert_eq!(
        left(app(), Runs::nothing()).as_deref(),
        Some(
            "the application keeps what its host does not run: the consumers of its queues, its scheduled jobs"
        )
    );
    let delivering = Runs::nothing().feature::<Consumers>();
    assert_eq!(
        left(app(), delivering.clone()).as_deref(),
        Some("the application keeps what its host does not run: its scheduled jobs")
    );
    assert_eq!(left(app(), delivering.jobs()), None);
    assert_eq!(left(app(), Runs::everything()), None);
}

#[cfg(feature = "schedule")]
#[test]
fn a_host_that_fires_no_job_refuses_an_application_of_a_job_of_a_moment() {
    let app = || {
        let app = App::new(());
        app.schedule_at(
            "post",
            |_| async { Ok::<_, std::io::Error>(None) },
            |_, _| async { Ok::<_, std::io::Error>(()) },
        )
        .unwrap()
    };
    assert_eq!(
        left(app(), Runs::nothing()).as_deref(),
        Some("the application keeps what its host does not run: its scheduled jobs")
    );
    assert_eq!(left(app(), Runs::nothing().jobs()), None);
}

/// Routes a part describes, each by its template.
struct Described(Vec<&'static str>);

impl Feature for Described {
    fn work(&self) -> Option<&'static str> {
        None
    }

    fn unnamed(&self, admitted: &dyn Fn(&PathTemplate) -> bool, routes: &mut Vec<String>) {
        let held = self.0.iter().filter(|written| {
            let template = PathTemplate::new(written).unwrap();
            admitted(&template)
        });
        routes.extend(held.map(|written| format!("GET {written}")));
    }
}

/// Whom an application admits first: anybody.
struct Anybody;

impl<C> crate::Extract<C> for Anybody {
    type Refused = std::convert::Infallible;

    fn wiring() -> crate::Wiring {
        crate::Wiring::nothing()
    }

    fn extract(
        _: &crate::Incoming,
        _: &std::sync::Arc<C>,
    ) -> Result<Self, std::convert::Infallible> {
        Ok(Self)
    }
}

#[test]
fn a_route_described_without_the_refusal_before_it_does_not_start() {
    let app = || {
        App::new(())
            .starting("never", async {
                Err::<(), _>(std::io::Error::other("the step was run"))
            })
            .keep(Contract(1))
            .keep(Described(vec!["/open", "/notes/{id}", "/mine"]))
    };
    let start = |app: App<()>| {
        let refused = lunarlight_testkit::answered(app.start(Runs::everything()));
        refused.unwrap().err().unwrap()
    };
    // Nobody is admitted first, so the step is what fails.
    assert_eq!(start(app()).kind(), "failed");
    let refused = start(app().admitting_first::<Anybody>(&["/open"]).unwrap());
    assert_eq!((refused.kind(), refused.step()), ("unnamed", None));
    assert!(std::error::Error::source(&refused).is_none());
    assert_eq!(
        refused.to_string(),
        "the application's contract does not name the refusal of whom it admits first: GET /notes/{id}, GET /mine"
    );
}

/// What a handler takes of the contract an application keeps.
struct Read;

impl<C> crate::Extract<C> for Read {
    type Refused = std::convert::Infallible;

    fn wiring() -> crate::Wiring {
        crate::Wiring::of(crate::Need::kept::<Contract>(
            "its contract",
            "keeping a `Contract`",
        ))
    }

    fn extract(_: &crate::Incoming, _: &std::sync::Arc<C>) -> Result<Self, Self::Refused> {
        Ok(Self)
    }
}

#[test]
fn a_part_an_application_keeps_meets_what_a_handler_needs_of_it() {
    let app = || App::new(()).get("/contract", |_: Read| async { "read" });
    let unkept = lunarlight_testkit::answered(app().unwrap().start(Runs::everything()))
        .unwrap()
        .err()
        .unwrap();
    assert_eq!(unkept.kind(), "unwired");
    assert_eq!(
        unkept.to_string(),
        "the application lacks what its routes take: \
         GET /contract takes its contract, which keeping a `Contract` gives"
    );
    let kept = app().unwrap().keep(Contract(3));
    let started = lunarlight_testkit::answered(kept.start(Runs::everything())).unwrap();
    assert!(started.is_ok());
}
