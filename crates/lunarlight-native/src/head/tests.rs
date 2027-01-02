use super::*;

async fn head(bytes: &[u8]) -> io::Result<Head> {
    let mut from = bytes;
    Head::read(&mut from).await
}

#[tokio::test]
async fn a_head_is_read_to_its_blank_line_and_no_further() {
    let mut from: &[u8] =
        b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nX-A: 1\r\nx-a:  2 \r\n\r\n\x81";
    let head = Head::read(&mut from).await.unwrap();
    assert_eq!(head.status(), 101);
    assert_eq!(head.values("UPGRADE").collect::<Vec<_>>(), ["websocket"]);
    assert_eq!(head.values("x-a").collect::<Vec<_>>(), ["1", "2"]);
    assert!(head.has("upgrade") && !head.has("connection"));
    assert_eq!(from, b"\x81", "what follows the head is left");
}

#[tokio::test]
async fn a_head_is_shown_by_its_status_alone() {
    let head = head(b"HTTP/1.1 200 OK\r\nSet-Cookie: session=s3cret\r\n\r\n")
        .await
        .unwrap();
    assert_eq!(format!("{head:?}"), "Head { status: 200, .. }");
}

#[tokio::test]
async fn a_head_that_is_no_http_or_too_long_is_refused() {
    for bytes in [
        &b"SSH-2.0-OpenSSH\r\n\r\n"[..],
        b"HTTP/1.1 2000 Odd\r\n\r\n",
        b"HTTP/1.1 20x Odd\r\n\r\n",
        b"HTTP/2 200\r\n\r\n",
        b"HTTP/1.1\r\n\r\n",
    ] {
        let refused = head(bytes).await.err().unwrap();
        assert_eq!(refused.to_string(), "its answer is not HTTP/1.1");
    }
    let mut long = b"HTTP/1.1 200 OK\r\n".to_vec();
    long.extend(vec![b'a'; MOST_HEAD_BYTES]);
    let refused = head(&long).await.err().unwrap();
    assert_eq!(refused.to_string(), "its answer's head is too long");
    let cut = head(b"HTTP/1.1 200 OK\r\n").await.err().unwrap();
    assert_eq!(cut.kind(), io::ErrorKind::UnexpectedEof);
}
