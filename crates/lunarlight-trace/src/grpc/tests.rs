use super::*;

#[test]
fn each_signal_is_exported_at_its_service_s_path() {
    assert_eq!(
        Signal::ALL.map(path),
        [
            "/opentelemetry.proto.collector.trace.v1.TraceService/Export",
            "/opentelemetry.proto.collector.metrics.v1.MetricsService/Export",
            "/opentelemetry.proto.collector.logs.v1.LogsService/Export",
        ]
    );
}

#[test]
fn a_message_is_framed_and_read_back() {
    let framed = framed(b"abc");
    assert_eq!(framed, [0, 0, 0, 0, 3, b'a', b'b', b'c']);
    assert_eq!(unframed(&framed), Some(b"abc".as_slice()));
    assert_eq!(unframed(&[0, 0, 0, 0, 0]), Some(b"".as_slice()));
    assert_eq!(unframed(&[]), None);
    assert_eq!(unframed(&[0, 0, 0]), None);
    assert_eq!(unframed(&[1, 0, 0, 0, 0]), None);
    assert_eq!(unframed(&[0, 0, 0, 0, 4, 1]), None);
    assert_eq!(unframed(&[0, 0, 1, 0, 1]), None);
}

#[test]
fn a_status_is_read_and_one_that_says_none_is_unknown() {
    assert_eq!(status(Some("0")), OK);
    assert_eq!(status(Some(" 14 ")), 14);
    assert_eq!(status(Some("busy")), UNKNOWN);
    assert_eq!(status(None), UNKNOWN);
}

#[test]
fn a_message_of_the_most_bytes_is_read_and_one_longer_is_not() {
    let most = vec![0; MOST_MESSAGE];
    assert_eq!(
        unframed(&framed(&most)).map(<[u8]>::len),
        Some(MOST_MESSAGE)
    );
    let longer = vec![0; MOST_MESSAGE + 1];
    assert_eq!(unframed(&framed(&longer)), None);
}
