use super::*;

#[test]
fn a_request_with_no_host_is_given_the_host_and_the_port_it_was_sent_to() {
    let host = |uri: &str, sent: Option<&str>| {
        let mut request = Request::get(uri);
        if let Some(sent) = sent {
            request = request.header(HOST, sent);
        }
        let mut request = request.body(()).unwrap();
        hosted(&mut request);
        request
            .headers()
            .get(HOST)
            .map(|host| host.to_str().unwrap().to_owned())
    };
    assert_eq!(
        host("http://notes.example/a", None).as_deref(),
        Some("notes.example")
    );
    assert_eq!(
        host("https://user:pass@[::1]:8443/a", None).as_deref(),
        Some("[::1]:8443")
    );
    assert_eq!(
        host("http://notes.example/a", Some("other.example")).as_deref(),
        Some("other.example")
    );
    assert_eq!(host("/a", None), None);
}
