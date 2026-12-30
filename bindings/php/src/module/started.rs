//! What the extension does as PHP starts it, apart from the entry point:
//! each component's step, in the order the enums and interfaces it
//! registers are made, and why a component has one.

/// What PHP is told of starting the extension, as the entry point's
/// `startup` says.
pub(super) fn started(kind: i32, module_number: i32) -> i32 {
    crate::fault::startup();
    // Every class registered is given the handler that makes two of its
    // objects equal only where they are one (`identity`).
    #[cfg(any(
        feature = "activitypub",
        feature = "backoff",
        feature = "cassette",
        feature = "cbor",
        feature = "ci",
        feature = "clock",
        feature = "cloudevents",
        feature = "codegen",
        feature = "codeowners",
        feature = "config",
        feature = "crawl",
        feature = "crypto",
        feature = "csv",
        feature = "doctor",
        feature = "egress",
        feature = "gateway",
        feature = "glob",
        feature = "http",
        feature = "ical",
        feature = "ident",
        feature = "ip",
        feature = "json",
        feature = "jsonld",
        feature = "locale",
        feature = "mail",
        feature = "merge",
        feature = "messageformat",
        feature = "named",
        feature = "oauth",
        feature = "openid",
        feature = "problem",
        feature = "prose",
        feature = "redact",
        feature = "schedule",
        feature = "secret",
        feature = "shown",
        feature = "socket",
        feature = "sse",
        feature = "statement",
        feature = "token",
        feature = "toml",
        feature = "trace",
        feature = "units",
        feature = "webpush",
        feature = "yaml"
    ))]
    crate::identity::startup();
    let steps: &[fn() -> ext_php_rs::error::Result<()>] = &[
        // `activitypub`'s `Context` is made as `http`'s enums are, as a case
        // of it is the default of a parameter.
        #[cfg(feature = "activitypub")]
        crate::activitypub::startup,
        #[cfg(feature = "cbor")]
        crate::cbor::startup,
        // `ci`'s enums are made as `http`'s are.
        #[cfg(feature = "ci")]
        crate::ci::startup,
        // `cloudevents`' enums are made as `http`'s are.
        #[cfg(feature = "cloudevents")]
        crate::cloudevents::startup,
        // `codegen`'s `Language` has methods of its cases, and its `Place` a
        // case named `Function`, a word of PHP's, which
        // `#[php_enum]` refuses.
        #[cfg(feature = "codegen")]
        crate::codegen::startup,
        // `config`'s enums have cases named `List` and `Array`, a word and a
        // type of PHP's, which `#[php_enum]` refuses.
        #[cfg(feature = "config")]
        crate::config::startup,
        // `crypto`'s `Hash` has methods of its cases.
        #[cfg(feature = "crypto")]
        crate::crypto::startup,
        // `egress`'s enums are made as `http`'s are.
        #[cfg(feature = "egress")]
        crate::egress::startup,
        // `glob`'s `Reason` has a case named `Parent`, as PHP names a class's
        // parent, `schedule`'s one named `Never`, one of PHP's types, and
        // `yaml`'s one named `Empty`, a word of PHP's, which `#[php_enum]`
        // refuses: their cases are registered by their names.
        #[cfg(feature = "glob")]
        crate::cases::plain::<crate::glob::Reason>,
        // `http`'s enums have cases named as PHP's words, `Empty` among
        // them, which `#[php_enum]` refuses.
        #[cfg(feature = "http")]
        crate::http::startup,
        // `ical`'s `Reason` has a case named `Empty` too.
        #[cfg(feature = "ical")]
        crate::cases::plain::<crate::ical::Reason>,
        // `ident`'s `Reason` has a case named `Empty`, a word of PHP's, which
        // `#[php_enum]` refuses, and its enums have methods of their cases.
        #[cfg(feature = "ident")]
        crate::ident::startup,
        #[cfg(feature = "ip")]
        crate::ip::startup,
        #[cfg(feature = "locale")]
        crate::locale::startup,
        #[cfg(feature = "messageformat")]
        crate::messageformat::startup,
        // `named`'s `Casing` has a method of its cases.
        #[cfg(feature = "named")]
        crate::named::startup,
        // `oauth`'s `WellKnown` has methods of its cases, and its
        // `Vendors\Cloud` a case named `Public`, a word of PHP's.
        #[cfg(feature = "oauth")]
        crate::oauth::startup,
        // `openid`'s `Timing` and `Reason` have methods of their cases.
        #[cfg(feature = "openid")]
        crate::openid::startup,
        #[cfg(feature = "schedule")]
        crate::cases::plain::<crate::schedule::Reason>,
        #[cfg(feature = "secret")]
        crate::secret::startup,
        // `socket`'s enums are made as `http`'s are.
        #[cfg(feature = "socket")]
        crate::socket::startup,
        // `statement`'s `Format` has static methods that name a format.
        #[cfg(feature = "statement")]
        crate::statement::startup,
        // `toml`'s `ValueKind` and `Spelt` have a case named `Bool`.
        #[cfg(feature = "toml")]
        crate::toml::startup,
        #[cfg(feature = "units")]
        crate::units::startup,
        #[cfg(feature = "webhook")]
        crate::webhook::startup,
        #[cfg(feature = "yaml")]
        crate::cases::plain::<crate::yaml::Reason>,
    ];
    let started = steps.iter().try_for_each(|step| step());
    started.map_or(super::FAILURE, |()| {
        crate::version::startup(kind, module_number)
    })
}
