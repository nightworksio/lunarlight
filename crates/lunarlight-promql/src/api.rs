//! Prometheus' HTTP API: what a request asks, and the answer as Prometheus
//! writes it.

mod reply;
mod request;

use std::collections::BTreeSet;

use lunarlight_clock::Clock;
use lunarlight_http::Method;

use crate::answer::Cost;
use crate::engine::{Engine, Query, Settings};
use crate::error::{Error, Kind};
use crate::labels::Labels;
use crate::matcher::Matcher;
use crate::meter::Meter;
use crate::samples::{Samples, Selection};

use reply::{Failed, Failure};
use request::Request;

pub use reply::Reply;

/// What is said where there is more than was asked for.
const TRUNCATED: &str = "results truncated due to limit";

/// The one of Prometheus' addresses that a request is for, each below
/// `/api/v1`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Endpoint {
    /// `query`: the answer to a query about one moment.
    Query,
    /// `query_range`: the answers over a range.
    QueryRange,
    /// `series`: the labels of each series that matches.
    Series,
    /// `labels`: the names of the labels there are.
    Labels,
    /// `label/<name>/values`: the values one of them has.
    LabelValues(String),
    /// `metadata`: what is known of each metric.
    Metadata,
}

impl Endpoint {
    /// The one at `path`, which is what follows `/api/v1/`, its escapes
    /// read.
    ///
    /// ```
    /// use lunarlight_promql::Endpoint;
    ///
    /// assert_eq!(Endpoint::at("query"), Some(Endpoint::Query));
    /// let values = Endpoint::at("label/job/values");
    /// assert_eq!(values, Some(Endpoint::LabelValues("job".to_owned())));
    /// assert_eq!(Endpoint::at("rules"), None);
    /// ```
    #[must_use]
    pub fn at(path: &str) -> Option<Self> {
        Some(match path {
            "query" => Self::Query,
            "query_range" => Self::QueryRange,
            "series" => Self::Series,
            "labels" => Self::Labels,
            "metadata" => Self::Metadata,
            _ => {
                let name = path.strip_prefix("label/")?.strip_suffix("/values")?;
                Self::LabelValues(name.to_owned())
            }
        })
    }

    /// The methods it is asked with. A `POST` carries the parameters as a
    /// form, for a query too long for an address.
    #[must_use]
    pub const fn methods(&self) -> &'static [Method] {
        match self {
            Self::LabelValues(_) | Self::Metadata => &[Method::Get],
            _ => &[Method::Get, Method::Post],
        }
    }
}

/// Prometheus' HTTP API over an engine: a request's parameters in, and the
/// status and the body of its answer out.
///
/// It opens no socket and knows no server. Whoever serves it finds the
/// [`Endpoint`] of a request, refuses a method it is not asked with, and
/// decides who may ask: Prometheus' own API asks nobody who they are.
#[derive(Debug, Clone)]
pub struct Api<S, C> {
    engine: Engine<S, C>,
}

impl<S: Samples, C: Clock> Api<S, C> {
    /// The API over `engine`, within whose bounds every request is
    /// answered.
    #[must_use]
    pub const fn new(engine: Engine<S, C>) -> Self {
        Self { engine }
    }

    /// The answer of `endpoint` to a request with the query `query`, what
    /// follows the `?` of its address, and the form `form`, its body where
    /// it is a `POST`.
    pub async fn answer(&self, endpoint: &Endpoint, query: &str, form: &[u8]) -> Reply {
        let answered = match Request::read(query, form) {
            Ok(request) => self.answered(endpoint, &request).await,
            Err(failed) => Err(failed),
        };
        answered.unwrap_or_else(Failed::reply)
    }

    /// The answer of `endpoint` to `request`.
    async fn answered(&self, endpoint: &Endpoint, request: &Request) -> Result<Reply, Failed> {
        match endpoint {
            Endpoint::Query => self.query(request).await,
            Endpoint::QueryRange => self.query_range(request).await,
            Endpoint::Series => self.series(request).await,
            Endpoint::Labels => self.labels(request).await,
            Endpoint::LabelValues(name) => self.label_values(name, request).await,
            Endpoint::Metadata => self.metadata(request).await,
        }
    }

    /// This moment, in milliseconds.
    fn now(&self) -> i64 {
        self.engine.clock().now().as_millisecond()
    }

    /// How the engine answers `request`: no longer than it says, and looking
    /// back as far.
    fn settings(&self, request: &Request) -> Result<Settings, Failed> {
        let mut settings = self.engine.settings();
        if let Some(timeout) = request.positive("timeout")? {
            settings.limits = settings
                .limits
                .time(settings.limits.most_time().min(timeout));
        }
        if let Some(lookback) = request.positive("lookback_delta")? {
            settings.lookback = i64::try_from(lookback.as_millis())
                .unwrap_or(i64::MAX)
                .max(1);
        }
        Ok(settings)
    }

    /// The query `request` asks.
    fn asked(settings: Settings, request: &Request) -> Result<Query, Failed> {
        Query::parse(request.text("query"), settings.limits)
            .map_err(|error| Failed::parameter("query", &error))
    }

    /// The answer to a query about one moment.
    async fn query(&self, request: &Request) -> Result<Reply, Failed> {
        let limit = request.limit()?;
        let at = request.time("time", self.now())?;
        let settings = self.settings(request)?;
        let query = Self::asked(settings, request)?;
        let answer = Box::pin(self.engine.instant_by(settings, &query, at)).await?;
        Ok(Reply::answer(answer, limit))
    }

    /// The answers to a query over a range.
    async fn query_range(&self, request: &Request) -> Result<Reply, Failed> {
        let limit = request.limit()?;
        let start = request.needed_time("start")?;
        let end = request.needed_time("end")?;
        if end < start {
            let why = "end timestamp must not be before start time";
            return Err(Failed::parameter("end", &why));
        }
        let step = request.step()?;
        let settings = self.settings(request)?;
        let steps = settings.limits.most_steps().saturating_sub(1);
        let asked = end.saturating_sub(start).checked_div(step);
        let asked = usize::try_from(asked.unwrap_or(i64::MAX)).unwrap_or(usize::MAX);
        if asked > steps {
            return Err(Failed::new(
                Failure::BadData,
                format!(
                    "exceeded maximum resolution of {steps} points per timeseries. Try \
                     decreasing the query resolution (?step=XX)"
                ),
            ));
        }
        let query = Self::asked(settings, request)?;
        let answer = self.engine.range_by(settings, &query, (start, end, step));
        Ok(Reply::answer(Box::pin(answer).await?, limit))
    }

    /// The labels of each series that `request` matches, each once and in
    /// order, and what finding them cost. Where it matches nothing in
    /// particular it is every series.
    async fn found(&self, request: &Request) -> Result<(BTreeSet<Labels>, Cost), Failed> {
        let limits = self.engine.settings().limits;
        let from = request.time("start", i64::MIN)?;
        let to = request.time("end", i64::MAX)?;
        let most = limits.most_expressions();
        // Every one of them is held at once, so they share what one query
        // may hold.
        let mut left = most;
        let mut asked: Vec<Vec<Matcher>> = Vec::new();
        for matched in request.all("match[]") {
            if asked.len() >= most {
                let why = format!("there are more than the {most} that are read");
                return Err(Failed::parameter("match[]", &why));
            }
            let query = Query::parse(matched, limits.expressions(left))
                .map_err(|error| Failed::parameter("match[]", &error))?;
            let matchers = query.matchers().ok_or_else(|| {
                Failed::parameter("match[]", &"it has to be a selector and nothing else")
            })?;
            let expressions = matchers.iter().filter(|matcher| matcher.is_expression());
            left = left.saturating_sub(expressions.count());
            asked.push(matchers.to_vec());
        }
        if asked.is_empty() {
            asked.push(Vec::new());
        }
        let most_series = limits.most_series();
        let meter = Meter::new(self.engine.clock(), limits);
        let mut found = BTreeSet::new();
        for matchers in asked {
            let selection = Selection {
                matchers,
                from,
                to,
                most_series,
                most_samples: limits.most_samples(),
                work: meter.shared(),
            };
            let series = self.engine.samples().series(selection).await;
            let series = series.map_err(|error| Failed::store(limits.failed(error)))?;
            // Each may take as long as the store has series.
            meter
                .time()
                .map_err(|kind| Failed::from(Error::whole(kind)))?;
            found.extend(series);
            if found.len() > most_series {
                let most = most_series;
                return Err(Failed::store(Kind::TooManySeries { most }));
            }
        }
        Ok((found, meter.cost()))
    }

    /// The labels of each series that matches.
    async fn series(&self, request: &Request) -> Result<Reply, Failed> {
        if request.all("match[]").next().is_none() {
            let why = "no match[] parameter provided".to_owned();
            return Err(Failed::new(Failure::BadData, why));
        }
        let limit = request.limit()?;
        let (found, cost) = self.found(request).await?;
        Ok(Reply::series(&found, limit).costing(cost))
    }

    /// The names of the labels the series that match have.
    async fn labels(&self, request: &Request) -> Result<Reply, Failed> {
        let limit = request.limit()?;
        let (found, cost) = self.found(request).await?;
        let names = found.iter().flat_map(Labels::iter).map(|(name, _)| name);
        Ok(Reply::texts(&names.collect(), limit).costing(cost))
    }

    /// The values the label `name` has in the series that match.
    async fn label_values(&self, name: &str, request: &Request) -> Result<Reply, Failed> {
        let name = request::unescaped(name);
        if name.is_empty() {
            let why = "invalid label name: \"\"".to_owned();
            return Err(Failed::new(Failure::BadData, why));
        }
        let limit = request.limit()?;
        let (found, cost) = self.found(request).await?;
        let values = found.iter().map(|labels| labels.get(&name));
        let values = values.filter(|value| !value.is_empty());
        Ok(Reply::texts(&values.collect(), limit).costing(cost))
    }

    /// What is known of each metric, or of the one asked about.
    async fn metadata(&self, request: &Request) -> Result<Reply, Failed> {
        let limit = request.whole("limit")?;
        let each = request.whole("limit_per_metric")?;
        let metric = Some(request.text("metric").to_owned()).filter(|name| !name.is_empty());
        let most = self.engine.settings().limits.most_series();
        let known = self.engine.samples().metadata(metric, most).await;
        let known = known.map_err(|error| Failed::store(Kind::Samples(error)))?;
        // Below none is no limit, and so is none for each metric.
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        let each = usize::try_from(each).ok().filter(|each| *each > 0);
        Ok(Reply::metadata(&known, limit, each.unwrap_or(usize::MAX)))
    }
}

#[cfg(test)]
mod tests;
