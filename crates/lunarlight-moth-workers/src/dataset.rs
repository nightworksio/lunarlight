//! A meter's points written to a dataset of Workers Analytics Engine once
//! the application has answered.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use js_sys::{Array, Object, Reflect};
use lunarlight_moth::{After, Then};
use lunarlight_port::Boxed;
use lunarlight_trace::{Meter, Metric, Temporality};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use worker::web_sys::console;

use crate::analytics::{Cumulative, DataPoint, MOST_POINTS, data_points};

#[wasm_bindgen]
extern "C" {
    /// A dataset of Analytics Engine, as the runtime binds it.
    #[derive(Clone)]
    type Dataset;

    /// Writes one data point, which the runtime sends once the invocation
    /// is done; it throws where the point is not one the dataset keeps.
    #[wasm_bindgen(method, catch, js_name = writeDataPoint)]
    fn write_data_point(this: &Dataset, point: &Object) -> Result<(), JsValue>;
}

/// What came of the points read from the meter: how many were written,
/// refused as no data point holds them, and thrown back by the runtime.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Written {
    /// Points the dataset was written.
    pub written: u64,
    /// Points of a metric no data point holds, as `Unwritable` says, and
    /// those past the most one invocation writes.
    pub refused: u64,
    /// Points the runtime threw at.
    pub failed: u64,
}

/// What writes a meter's points to a dataset of Workers Analytics Engine
/// once the application has answered: an `After` the application is
/// handed, which a Worker runs through `waitUntil`.
///
/// Each time it runs, the meter is read, as `Meter::collect` reads a meter
/// whose points are delta, and each point is written as a data point, as
/// [`analytics`](crate::analytics) says. A metric no data point holds is
/// refused whole, with a line of the console that names it, and at most
/// [`MOST_POINTS`] are written in one invocation, as the runtime takes no
/// more: the rest are refused, and counted, rather than dropped unseen.
/// What came of each is counted in [`Analytics::written`].
///
/// It is used on the thread it was made on, which in a Worker is the only
/// one; a clone counts with it.
#[derive(Clone)]
pub struct Analytics {
    meter: Meter,
    dataset: SendWrapper<Dataset>,
    written: Arc<Counted>,
}

/// The dataset is the runtime's; what was written is shown.
impl fmt::Debug for Analytics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Analytics")
            .field("written", &self.written())
            .finish_non_exhaustive()
    }
}

impl Analytics {
    /// What writes `meter`'s points to `dataset`, an Analytics Engine
    /// dataset's binding, such as `Env::binding("METRICS")` reads.
    ///
    /// # Errors
    ///
    /// [`Cumulative`] where `meter` counts cumulative points, which
    /// Analytics Engine would sum.
    pub fn new(dataset: JsValue, meter: &Meter) -> Result<Self, Cumulative> {
        if meter.temporality() != Temporality::Delta {
            return Err(Cumulative);
        }
        Ok(Self {
            meter: meter.clone(),
            dataset: SendWrapper::new(dataset.unchecked_into()),
            written: Arc::new(Counted::default()),
        })
    }

    /// What came of every point read so far.
    #[must_use]
    pub fn written(&self) -> Written {
        let read = |count: &AtomicU64| count.load(Ordering::Relaxed);
        Written {
            written: read(&self.written.written),
            refused: read(&self.written.refused),
            failed: read(&self.written.failed),
        }
    }
}

/// The counts behind [`Written`], shared by every clone.
#[derive(Default)]
struct Counted {
    written: AtomicU64,
    refused: AtomicU64,
    failed: AtomicU64,
}

impl Counted {
    /// Counts `points` more in `count`.
    fn add(count: &AtomicU64, points: usize) {
        let points = u64::try_from(points).unwrap_or(u64::MAX);
        count.fetch_add(points, Ordering::Relaxed);
    }
}

impl After for Analytics {
    fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
        let metrics = self.meter.collect();
        if metrics.is_empty() {
            return None;
        }
        let dataset = self.dataset.clone();
        let written = Arc::clone(&self.written);
        Some(Box::pin(SendWrapper::new(async move {
            write(&dataset, &metrics, &written);
        })))
    }
}

/// Writes each point of `metrics` to `dataset`, at most [`MOST_POINTS`],
/// counting in `written` what came of each.
fn write(dataset: &Dataset, metrics: &[Metric], written: &Counted) {
    let mut left = MOST_POINTS;
    for metric in metrics {
        let points = match data_points(metric) {
            Ok(points) => points,
            Err(unwritable) => {
                console::warn_1(&JsValue::from_str(&format!(
                    "lunarlight-moth-workers: {unwritable}"
                )));
                Counted::add(&written.refused, metric.points());
                continue;
            }
        };
        let (now, past) = points.split_at(points.len().min(left));
        left = left.saturating_sub(now.len());
        if !past.is_empty() {
            console::warn_1(&JsValue::from_str(&format!(
                "lunarlight-moth-workers: {} points of the metric `{}` are not written to Analytics Engine: an invocation writes {MOST_POINTS} at most",
                past.len(),
                metric.name()
            )));
            Counted::add(&written.refused, past.len());
        }
        for point in now {
            let count = match dataset.write_data_point(&object(point)) {
                Ok(()) => &written.written,
                Err(_) => &written.failed,
            };
            Counted::add(count, 1);
        }
    }
}

/// `point` as `writeDataPoint` takes it: `{ indexes, blobs, doubles }`.
fn object(point: &DataPoint) -> Object {
    let indexes = Array::of1(&JsValue::from_str(point.index()));
    let blobs: Array = point
        .blobs()
        .iter()
        .map(|blob| JsValue::from_str(blob))
        .collect();
    let doubles: Array = point
        .doubles()
        .iter()
        .map(|double| JsValue::from_f64(*double))
        .collect();
    let object = Object::new();
    for (name, value) in [
        ("indexes", JsValue::from(indexes)),
        ("blobs", blobs.into()),
        ("doubles", doubles.into()),
    ] {
        // Setting a member of an object made here throws for nothing.
        Reflect::set(&object, &JsValue::from_str(name), &value).ok();
    }
    object
}
