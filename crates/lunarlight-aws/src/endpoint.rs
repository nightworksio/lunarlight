//! Where a service is reached: in its region's partition, or at a URL the
//! caller or the platform names.

use lunarlight_http::base::origin_of;
use lunarlight_http::{Base, Plain};

use crate::error::{self, Error, named};
use crate::messages;

/// The variable naming the region, as Lambda and the AWS SDKs read it.
pub const REGION: &str = "AWS_REGION";

/// The variable naming the region where [`REGION`] names none, as the AWS
/// CLI writes it and the SDKs read it after [`REGION`].
pub const DEFAULT_REGION: &str = "AWS_DEFAULT_REGION";

/// The variable naming every service's endpoint, and, with `_` and a
/// service's identifier after it, that service's alone.
pub const ENDPOINT_URL: &str = "AWS_ENDPOINT_URL";

/// The variable that, set to `true`, has the endpoints the variables name
/// ignored.
pub const IGNORE_CONFIGURED_ENDPOINT_URLS: &str = "AWS_IGNORE_CONFIGURED_ENDPOINT_URLS";

/// The DNS suffix of each partition whose regions are named with a prefix
/// of their own, as AWS's partitions name them.
const PARTITIONS: [(&str, &str); 6] = [
    ("cn-", "amazonaws.com.cn"),
    ("us-iso-", "c2s.ic.gov"),
    ("us-isob-", "sc2s.sgov.gov"),
    ("us-isof-", "csp.hci.ic.gov"),
    ("eu-isoe-", "cloud.adc-e.uk"),
    ("eusc-", "amazonaws.eu"),
];

/// The DNS suffix of the commercial partition, and of `aws-us-gov`, whose
/// regions are named `us-gov-` and are reached under the same suffix.
const COMMERCIAL: &str = "amazonaws.com";

/// The DNS suffix of the partition `region` is in: `amazonaws.com.cn` for
/// `cn-north-1`, and `amazonaws.com` for every region no other partition
/// claims.
#[must_use]
pub fn dns_suffix(region: &str) -> &'static str {
    PARTITIONS
        .iter()
        .find(|(prefix, _)| region.starts_with(prefix))
        .map_or(COMMERCIAL, |(_, suffix)| suffix)
}

/// The region the variables `var` reads name, as the AWS SDKs read it:
/// [`REGION`], then [`DEFAULT_REGION`]. A variable that is set and empty
/// names none.
///
/// The name is not read further: a signer and an endpoint refuse one that
/// is not written as AWS writes a region, as [`is_region`](crate::is_region)
/// reads one.
///
/// `var` is handed in, so this reads no environment of its own and builds
/// where there is none: pass `|name| std::env::var(name).ok()` for the
/// process's.
///
/// # Errors
///
/// [`NoRegion`] where neither variable names one.
pub fn configured_region(var: impl Fn(&str) -> Option<String>) -> Result<String, NoRegion> {
    [REGION, DEFAULT_REGION]
        .into_iter()
        .find_map(|name| var(name).filter(|region| !region.is_empty()))
        .ok_or(NoRegion)
}

/// Neither [`REGION`] nor [`DEFAULT_REGION`] names a region: what is reached
/// in a region cannot be, and no region is guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoRegion;

impl NoRegion {
    /// The kind of the error, `no_region`, the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        "no_region"
    }
}

lunarlight_said::says!(NoRegion => messages::region_unset(REGION, DEFAULT_REGION));

impl std::error::Error for NoRegion {}

/// The endpoint the variables `var` reads name for the service whose
/// identifier is `service_id`, as the AWS SDKs read them: the service's own
/// variable, then every service's, and none where endpoints so named are
/// ignored. A variable that is set and empty names none.
///
/// The service's own variable is [`ENDPOINT_URL`], `_`, and the identifier
/// in capitals with `_` for each space and `-`: `AWS_ENDPOINT_URL_DYNAMODB`
/// for `DynamoDB`, and `AWS_ENDPOINT_URL_SESV2` for `SESv2`.
///
/// `var` is handed in, so this reads no environment of its own and builds
/// where there is none: pass `|name| std::env::var(name).ok()` for the
/// process's.
#[must_use]
pub fn configured(service_id: &str, var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let ignored = var(IGNORE_CONFIGURED_ENDPOINT_URLS);
    if ignored.is_some_and(|ignored| ignored.eq_ignore_ascii_case("true")) {
        return None;
    }
    let id = service_id.to_ascii_uppercase().replace([' ', '-'], "_");
    let own = format!("{ENDPOINT_URL}_{id}");
    [own.as_str(), ENDPOINT_URL]
        .into_iter()
        .find_map(|name| var(name).filter(|url| !url.is_empty()))
}

/// What may be shown of `url`, an endpoint a variable or a setting named
/// that is still to be read: its origin, without the login, path or query
/// it may carry, so that a URL with a password in it, which
/// [`Endpoint::given`] refuses, is not shown with it before it is refused;
/// and `no URL of a host` where it names none.
#[must_use]
pub fn shown_endpoint(url: &str) -> String {
    origin_of(url).unwrap_or_else(|| "no URL of a host".to_owned())
}

/// Where a service is reached: the base URL its paths are added to.
///
/// It holds no login, so it can be shown whole: a URL with one is refused.
/// An AWS service knows its caller by the signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    url: String,
}

impl Endpoint {
    /// The service whose endpoint prefix is `prefix` in `region`, at the
    /// region's own endpoint in its partition:
    /// `https://dynamodb.cn-north-1.amazonaws.com.cn` for `dynamodb` in
    /// `cn-north-1`.
    ///
    /// The prefix is the first label of the service's host, which for most
    /// services is the name it signs with, and for some is not: SES is
    /// reached at `email` and signs as `ses`.
    ///
    /// # Errors
    ///
    /// [`Error::Name`] when the prefix or the region is not named as AWS
    /// names one.
    pub fn regional(prefix: &str, region: &str) -> Result<Self, Error> {
        let (prefix, region) = (named(prefix)?, error::region(region)?);
        let url = format!("https://{prefix}.{region}.{}", dns_suffix(region));
        Ok(Self { url })
    }

    /// The endpoint at `url`: a local stand-in for a service, or one the
    /// platform names. A path in it is kept, and the paths of requests are
    /// added after it.
    ///
    /// It is read as `lunarlight_http::Base` reads a base, with plain HTTP
    /// allowed to this machine's own loopback address alone: a signed
    /// request carries its session token in a header, and a secret's answer
    /// carries the secret in its body, so neither crosses a network in the
    /// clear because a variable named an `http://` URL. An endpoint in a
    /// private network reached over plain HTTP is
    /// [`private`](Self::private). The URL is read byte by byte and kept as
    /// written, so that what is sent to is what the caller wrote, and not
    /// what a URL parser made of it.
    ///
    /// # Errors
    ///
    /// [`Error::Url`] when `url` is not one of a host over `https://`, or
    /// over `http://` to `localhost`, `127.0.0.1` or `[::1]`, in lower case,
    /// or holds a byte that is not printable ASCII, or has a login, a query
    /// or a fragment.
    pub fn given(url: &str) -> Result<Self, Error> {
        Self::read(url, Plain::Loopback)
    }

    /// The endpoint at `url` in a private network, which may be reached over
    /// plain HTTP at any host: a stand-in another container names, as
    /// `http://localstack:4566`. What a request carries, its session token
    /// included, crosses that network in the clear, so this is the caller's
    /// own choice, and no variable makes it.
    ///
    /// # Errors
    ///
    /// As [`given`](Self::given)'s, but for plain HTTP to another host.
    pub fn private(url: &str) -> Result<Self, Error> {
        Self::read(url, Plain::Allowed)
    }

    /// `url` read as a base, with plain HTTP where `plain` allows it.
    fn read(url: &str, plain: Plain) -> Result<Self, Error> {
        let base = Base::new(url, plain).map_err(|_| Error::Url)?;
        let url = base.as_str().trim_end_matches('/').to_owned();
        Ok(Self { url })
    }

    /// The endpoint at `given` where one is, and otherwise the region's
    /// own, as [`given`](Self::given) and [`regional`](Self::regional) make
    /// them.
    ///
    /// # Errors
    ///
    /// As theirs.
    pub fn resolved(prefix: &str, region: &str, given: Option<&str>) -> Result<Self, Error> {
        given.map_or_else(|| Self::regional(prefix, region), Self::given)
    }

    /// The same, with `given` in a private network, as
    /// [`private`](Self::private) reads it.
    ///
    /// # Errors
    ///
    /// As [`private`](Self::private)'s and [`regional`](Self::regional)'s.
    pub fn resolved_private(
        prefix: &str,
        region: &str,
        given: Option<&str>,
    ) -> Result<Self, Error> {
        given.map_or_else(|| Self::regional(prefix, region), Self::private)
    }

    /// Its base URL, without a `/` at the end.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The URL of `path` under it. `path` starts with `/`: `/` itself for a
    /// service whose API is at its root, as `DynamoDB`'s is.
    #[must_use]
    pub fn at(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_service_s_own_endpoint_is_in_its_region_s_partition() {
        let cases = [
            ("eu-west-1", "https://lambda.eu-west-1.amazonaws.com"),
            (
                "us-gov-west-1",
                "https://lambda.us-gov-west-1.amazonaws.com",
            ),
            ("cn-north-1", "https://lambda.cn-north-1.amazonaws.com.cn"),
            ("us-iso-east-1", "https://lambda.us-iso-east-1.c2s.ic.gov"),
            (
                "us-isob-east-1",
                "https://lambda.us-isob-east-1.sc2s.sgov.gov",
            ),
            (
                "us-isof-south-1",
                "https://lambda.us-isof-south-1.csp.hci.ic.gov",
            ),
            (
                "eu-isoe-west-1",
                "https://lambda.eu-isoe-west-1.cloud.adc-e.uk",
            ),
            (
                "eusc-de-east-1",
                "https://lambda.eusc-de-east-1.amazonaws.eu",
            ),
        ];
        for (region, url) in cases {
            let endpoint = Endpoint::regional("lambda", region).unwrap();
            assert_eq!(endpoint.url(), url, "{region}");
        }
        assert_eq!(dns_suffix("cn-northwest-1"), "amazonaws.com.cn");
        assert_eq!(dns_suffix("ap-east-1"), "amazonaws.com");
    }

    #[test]
    fn a_region_or_a_prefix_that_is_not_a_name_is_refused() {
        for (prefix, region) in [
            ("dynamodb", "x@evil.example/"),
            ("dynamodb", ""),
            ("dynamo.db", "eu-west-1"),
            ("", "eu-west-1"),
        ] {
            let refused = Endpoint::regional(prefix, region);
            assert_eq!(refused, Err(Error::Name), "{prefix} {region}");
        }
    }

    /// A host whose variables are `pairs`, which [`crate::provide`]'s tests
    /// read through too.
    pub(crate) fn vars(
        pairs: &'static [(&'static str, &'static str)],
    ) -> impl Fn(&str) -> Option<String> {
        move |name| {
            let found = pairs.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn the_region_is_aws_region_then_aws_default_region() {
        const BOTH: &[(&str, &str)] = &[
            ("AWS_REGION", "eu-west-1"),
            ("AWS_DEFAULT_REGION", "us-east-1"),
        ];
        const DEFAULT: &[(&str, &str)] = &[("AWS_REGION", ""), ("AWS_DEFAULT_REGION", "us-east-1")];
        const EMPTY: &[(&str, &str)] = &[("AWS_REGION", ""), ("AWS_DEFAULT_REGION", "")];
        assert_eq!(configured_region(vars(BOTH)), Ok("eu-west-1".to_owned()));
        assert_eq!(configured_region(vars(DEFAULT)), Ok("us-east-1".to_owned()));
        assert_eq!(configured_region(vars(EMPTY)), Err(NoRegion));
        assert_eq!(configured_region(vars(&[])), Err(NoRegion));
        assert_eq!(NoRegion.kind(), "no_region");
        assert_eq!(
            NoRegion.to_string(),
            "neither AWS_REGION nor AWS_DEFAULT_REGION is set"
        );
    }

    #[test]
    fn the_service_s_own_variable_names_its_endpoint_before_every_service_s() {
        const BOTH: &[(&str, &str)] = &[
            ("AWS_ENDPOINT_URL_LAMBDA", "http://lambda.local"),
            ("AWS_ENDPOINT_URL", "http://aws.local"),
        ];
        const EMPTY: &[(&str, &str)] = &[
            ("AWS_ENDPOINT_URL_LAMBDA", ""),
            ("AWS_ENDPOINT_URL", "http://aws.local"),
        ];
        const SPACED: &[(&str, &str)] = &[
            ("AWS_ENDPOINT_URL_ELASTIC_BEANSTALK", "http://eb.local"),
            ("AWS_ENDPOINT_URL_SSO_OIDC", "http://oidc.local"),
        ];
        let aws = Some("http://aws.local".to_owned());
        let lambda = Some("http://lambda.local".to_owned());
        assert_eq!(configured("lambda", vars(BOTH)), lambda);
        assert_eq!(configured("Lambda", vars(BOTH)), lambda);
        assert_eq!(configured("DynamoDB", vars(BOTH)), aws);
        assert_eq!(configured("lambda", vars(EMPTY)), aws);
        assert_eq!(configured("lambda", vars(&[])), None);
        let beanstalk = configured("Elastic Beanstalk", vars(SPACED));
        assert_eq!(beanstalk.as_deref(), Some("http://eb.local"));
        let oidc = configured("sso-oidc", vars(SPACED));
        assert_eq!(oidc.as_deref(), Some("http://oidc.local"));
    }

    #[test]
    fn endpoints_named_by_variables_are_ignored_where_a_variable_says_so() {
        const IGNORED: &[(&str, &str)] = &[
            ("AWS_IGNORE_CONFIGURED_ENDPOINT_URLS", "TRUE"),
            ("AWS_ENDPOINT_URL", "http://aws.local"),
        ];
        const HEEDED: &[(&str, &str)] = &[
            ("AWS_IGNORE_CONFIGURED_ENDPOINT_URLS", "false"),
            ("AWS_ENDPOINT_URL", "http://aws.local"),
        ];
        assert_eq!(configured("lambda", vars(IGNORED)), None);
        let heeded = configured("lambda", vars(HEEDED));
        assert_eq!(heeded.as_deref(), Some("http://aws.local"));
    }

    #[test]
    fn a_given_endpoint_keeps_its_path_and_takes_the_request_s_after_it() {
        let given = Endpoint::given("http://localhost:4566/aws/").unwrap();
        assert_eq!(given.url(), "http://localhost:4566/aws");
        assert_eq!(given.at("/2015"), "http://localhost:4566/aws/2015");
        let bare = Endpoint::given("https://Lambda.Example:443").unwrap();
        assert_eq!(bare.url(), "https://Lambda.Example:443");
        assert_eq!(bare.at("/"), "https://Lambda.Example:443/");
        let six = Endpoint::given("http://[::1]:8000").unwrap();
        assert_eq!(six.at("/"), "http://[::1]:8000/");
    }

    #[test]
    fn a_given_endpoint_is_reached_over_plain_http_on_this_machine_alone() {
        for url in [
            "http://localstack:4566",
            "http://10.0.0.7:9000",
            "http://minio.local",
        ] {
            assert_eq!(Endpoint::given(url), Err(Error::Url), "{url}");
            let private = Endpoint::private(url).unwrap();
            assert_eq!(private.url(), url);
        }
        for url in [
            "http://LOCALHOST:4566",
            "http://127.0.0.1:9000",
            "http://[::1]",
        ] {
            assert_eq!(Endpoint::given(url).unwrap().url(), url);
        }
        let secure = Endpoint::given("https://minio.example").unwrap();
        assert_eq!(secure.url(), "https://minio.example");
    }

    #[test]
    fn a_private_endpoint_is_refused_as_a_given_one_is_but_for_its_host() {
        for url in [
            "https://bot@minio.local",
            "http://minio.local/?x=1",
            "HTTP://minio.local",
            "ftp://minio.local",
        ] {
            assert_eq!(Endpoint::private(url), Err(Error::Url), "{url}");
        }
    }

    #[test]
    fn an_endpoint_is_shown_by_its_origin_without_its_login() {
        let cases = [
            (
                "https://user:pass@minio.local/base?q",
                "https://minio.local",
            ),
            ("http://localhost:4566", "http://localhost:4566"),
            ("user:pass@minio.local", "no URL of a host"),
        ];
        for (url, shown) in cases {
            assert_eq!(shown_endpoint(url), shown, "{url}");
        }
    }

    #[test]
    fn a_given_endpoint_that_is_no_base_url_of_a_host_is_refused() {
        for url in [
            "localhost:4566",
            "data:,x",
            "",
            "ftp://files.example",
            "http://localhost:4566/aws/?x=1",
            "http://localhost:4566/aws#top",
            "https://bot@dynamodb.example",
            "https://:secret@dynamodb.example",
            "https://@dynamodb.example",
            "file:///tmp",
            "HTTP://localhost:4566",
            " http://localhost:4566",
            "https://bücher.example",
            "http:localhost:4566",
            "http:\\\\localhost:4566",
            "http://localhost:/",
        ] {
            assert_eq!(Endpoint::given(url), Err(Error::Url), "{url}");
        }
    }

    #[test]
    fn an_endpoint_is_the_given_one_where_there_is_one() {
        let own = Endpoint::resolved("dynamodb", "cn-north-1", None).unwrap();
        assert_eq!(own.url(), "https://dynamodb.cn-north-1.amazonaws.com.cn");
        assert_eq!(own.at("/"), "https://dynamodb.cn-north-1.amazonaws.com.cn/");
        let local = Some("http://localhost:8000");
        let given = Endpoint::resolved("dynamodb", "eu-west-1", local).unwrap();
        assert_eq!(given.url(), "http://localhost:8000");
        let wrong = Endpoint::resolved("dynamodb", "eu-west-1", Some("localhost"));
        assert_eq!(wrong, Err(Error::Url));
        let unnamed = Endpoint::resolved("dynamodb", "eu west", None);
        assert_eq!(unnamed, Err(Error::Name));
    }

    #[test]
    fn a_private_endpoint_is_the_given_one_where_there_is_one() {
        let compose = Some("http://dynamodb-local:8000/");
        let refused = Endpoint::resolved("dynamodb", "eu-west-1", compose);
        assert_eq!(refused, Err(Error::Url));
        let private = Endpoint::resolved_private("dynamodb", "eu-west-1", compose).unwrap();
        assert_eq!(private.url(), "http://dynamodb-local:8000");
        let own = Endpoint::resolved_private("dynamodb", "eu-west-1", None).unwrap();
        assert_eq!(own.url(), "https://dynamodb.eu-west-1.amazonaws.com");
        let unnamed = Endpoint::resolved_private("dynamodb", "eu west", None);
        assert_eq!(unnamed, Err(Error::Name));
    }
}
