use std::fmt::Write as _;

use super::*;
use crate::context::SpanContext;
use crate::id::{SpanId, TraceId};
use crate::limits::Limits;
use crate::log::{LogParts, Severity};
use crate::metric::{Counted, Temporality};
use crate::span::{Kind, SpanParts};
use crate::testing::Rules;

/// `bytes` as lowercase hexadecimal digits.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// The bytes the hexadecimal digits `hex` write, spaces aside.
fn unhex(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex.bytes().filter(|digit| *digit != b' ').collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// The service `s`, written down by the scope `t` of the version `1`.
fn service() -> (Resource, Scope) {
    let resource = Resource::of(&Rules::shipped(), Limits::new(), "s", []);
    (resource, Scope::new("t").version("1"))
}

/// The context of trace `01…` and span `02…`, sampled.
fn context() -> SpanContext {
    SpanContext::new(
        TraceId::from_bytes([1; 16]).unwrap(),
        SpanId::from_bytes([2; 8]).unwrap(),
        true,
    )
}

#[test]
fn a_varint_takes_seven_bits_a_byte_lowest_first() {
    let mut out = Writer::default();
    for value in [0, 1, 127, 128, 300, u64::MAX] {
        out.varint(value);
    }
    assert_eq!(hex(&out.0), "00017f8001ac02ffffffffffffffffff01");
    for (value, written) in [
        (0_u64, "00"),
        (300, "ac02"),
        (u64::MAX, "ffffffffffffffffff01"),
    ] {
        let written = unhex(written);
        let mut read = written.as_slice();
        assert_eq!(read_varint(&mut read), Some(value));
        assert_eq!(read, &[] as &[u8]);
    }
    assert_eq!(read_varint(&mut [0x80].as_slice()), None);
    assert_eq!(read_varint(&mut [0xff; 11].as_slice()), None);
}

#[test]
fn a_span_is_written_field_by_field_in_the_order_of_their_numbers() {
    let (resource, scope) = service();
    let parts = SpanParts {
        name: "n".to_owned(),
        kind: Kind::Server,
        context: context(),
        parent: Some(context()),
        start: 1,
        end: 2,
        attributes: vec![
            ("b".to_owned(), Value::from(true)),
            ("i".to_owned(), Value::from(-1_i64)),
            ("d".to_owned(), Value::from(0.5)),
            ("t".to_owned(), Value::from("")),
        ],
        status: Status::Error("e".to_owned()),
    };
    let span = SpanRecord::of(&Rules::shipped(), Limits::new(), parts);
    assert_eq!(hex(&traces(&resource, &scope, &[span])), SPAN);
}

#[test]
fn a_metric_writes_its_points_and_a_histogram_packs_its_buckets() {
    let (resource, scope) = service();
    let shipped = Rules::shipped();
    let sum = Metric::new(
        "c",
        "d",
        "u",
        Data::Sum {
            temporality: Temporality::Cumulative,
            monotonic: true,
            points: vec![
                NumberPoint::of(
                    &shipped,
                    Limits::new(),
                    [("k".to_owned(), Value::from("v"))],
                    1,
                    2,
                    Number::Int(-1),
                ),
                NumberPoint::of(&shipped, Limits::new(), [], 1, 2, Number::Double(0.0)),
            ],
        },
    );
    let histogram = Metric::new(
        "h",
        "",
        "s",
        Data::Histogram {
            temporality: Temporality::Delta,
            points: vec![
                HistogramPoint::of(
                    &shipped,
                    Limits::new(),
                    [],
                    1,
                    2,
                    vec![1.0],
                    Counted {
                        count: 2,
                        sum: 1.5,
                        min: Some(0.5),
                        max: Some(1.0),
                        buckets: vec![2, 0],
                    },
                ),
                HistogramPoint::of(
                    &shipped,
                    Limits::new(),
                    [],
                    1,
                    2,
                    vec![],
                    Counted {
                        count: 0,
                        sum: 0.0,
                        min: None,
                        max: None,
                        buckets: vec![0],
                    },
                ),
            ],
        },
    );
    assert_eq!(hex(&metrics(&resource, &scope, &[sum, histogram])), METRICS);
}

#[test]
fn a_log_record_carries_its_trace_its_span_and_their_flags() {
    let (resource, scope) = service();
    let carried = LogParts {
        time: 3,
        severity: Severity::Info,
        body: "b".to_owned(),
        attributes: vec![("k".to_owned(), Value::from(-1_i64))],
        context: Some(context()),
    };
    let plain = LogParts {
        time: 0,
        severity: Severity::Trace,
        body: String::new(),
        attributes: vec![],
        context: None,
    };
    let records =
        [carried, plain].map(|parts| LogRecord::of(&Rules::shipped(), Limits::new(), parts));
    assert_eq!(hex(&logs(&resource, &scope, &records)), LOGS);
}

#[test]
fn a_partial_success_in_protobuf_says_how_many_were_rejected() {
    // An unknown field of each wire type, then `partial_success` of
    // `rejected_…` 3 and an error message.
    let answer = unhex("0801 110000000000000000 1d00000000 0a06 0803 12026f6b");
    assert_eq!(rejected(&answer), 3);
    assert_eq!(rejected(&[]), 0);
    assert_eq!(rejected(&unhex("0a00")), 0);
    assert_eq!(rejected(&unhex("0a02")), 0);
    assert_eq!(rejected(&unhex("0b")), 0);
    assert_eq!(rejected(&unhex("11")), 0);
    assert_eq!(rejected(&unhex("1d00")), 0);
    assert_eq!(rejected(&unhex("0a ff")), 0);
    // The partial success is the first field of its number that holds a
    // message, and its count the first varint of its number.
    assert_eq!(rejected(&unhex("1200 0a02 0805")), 5);
    assert_eq!(rejected(&unhex("0a04 1007 0805")), 5);
}

// Each of these is what `opentelemetry-proto`'s own classes read as the
// message the test builds, and write again byte for byte.

const SPAN: &str = concat!(
    "0aa2010a150a130a0c736572766963652e6e616d6512030a01731288010a060a0174120131127e0a10",
    "0101010101010101010101010101010112080202020202020202220802020202020202022a016e3002",
    "3901000000000000004102000000000000004a070a0162120210014a100a0169120b18ffffffffffff",
    "ffffff014a0e0a0164120921000000000000e03f4a070a017412020a007a0512016518028501010100",
    "00",
);

const METRICS: &str = concat!(
    "0aff010a150a130a0c736572766963652e6e616d6512030a017312e5010a060a017412013112530a01",
    "631201641a01753a480a2511010000000000000019020000000000000031ffffffffffffffff3a080a",
    "016b12030a01760a1b110100000000000000190200000000000000210000000000000000100218011285",
    "010a01681a01734a7d0a5211010000000000000019020000000000000021020000000000000029000000",
    "000000f83f3210020000000000000000000000000000003a08000000000000f03f59000000000000e03f",
    "61000000000000f03f0a25110100000000000000190200000000000000290000000000000000320800",
    "000000000000001001",
);

const LOGS: &str = concat!(
    "0a84010a150a130a0c736572766963652e6e616d6512030a0173126b0a060a0174120131125209030000",
    "000000000010091a04494e464f2a030a016232100a016b120b18ffffffffffffffffff01450100000",
    "04a100101010101010101010101010101010152080202020202020202590300000000000000120d1001",
    "1a0554524143452a020a00",
);
