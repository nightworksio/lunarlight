use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use lunarlight_testkit::exchange::response;
use serde_json::json;

use super::*;
use crate::testing::{self, Read, owned};

/// How long reading a page may take. It takes milliseconds: a reader that
/// never comes to the page's end fails the test here rather than hold its
/// thread.
const IN_TIME: Duration = Duration::from_secs(10);

fn project(api_version: &str, versions: &[&str], files: &Value) -> String {
    json!({
        "meta": {"api-version": api_version, "_last-serial": 7},
        "name": "python-dateutil",
        "versions": versions,
        "files": files,
    })
    .to_string()
}

fn file(filename: &str, uploaded: &str, yanked: &Value) -> Value {
    json!({
        "filename": filename,
        "url": format!("https://files.example/{filename}"),
        "hashes": {"sha256": "00"},
        "upload-time": uploaded,
        "yanked": yanked,
        "size": 1,
    })
}

fn read(name: &str, media: &str, body: &str) -> Read {
    let (name, media, body) = (name.to_owned(), media.to_owned(), body.to_owned());
    let (answer, answered) = mpsc::channel();
    let reading = move || {
        let page = response(200, &[("Content-Type", media.as_str())], body.as_str());
        answer.send(testing::read(found(&name, &page, body.as_bytes())))
    };
    thread::Builder::new().spawn(reading).unwrap();
    answered
        .recv_timeout(IN_TIME)
        .expect("the page is read to its end in time")
}

fn json_page(body: &str) -> Read {
    read("python-dateutil", SIMPLE_JSON, body)
}

#[test]
fn a_project_is_asked_for_at_its_normalised_name() {
    assert_eq!(path("Foo.Bar"), "/foo-bar/");
    assert_eq!(
        page("Foo_Bar", "1.0rc1"),
        "https://pypi.org/project/foo-bar/1.0rc1/"
    );
}

#[test]
fn each_version_is_published_when_its_first_file_not_yanked_was_uploaded() {
    let files = json!([
        file(
            "python-dateutil-2.8.2.tar.gz",
            "2021-07-08T10:00:00.000000Z",
            &json!(false)
        ),
        file(
            "python_dateutil-2.8.2-py2.py3-none-any.whl",
            "2021-07-08T09:00:00.123456Z",
            &json!(false)
        ),
        file(
            "python-dateutil-2.8.1.tar.gz",
            "2019-11-03T10:00:00Z",
            &json!(true)
        ),
        file(
            "python-dateutil-2.8.0.tar.gz",
            "2019-02-05T10:00:00Z",
            &json!("broken")
        ),
        file(
            "python-dateutil-2.9.0rc1.tar.gz",
            "2024-02-29T10:00:00Z",
            &json!(false)
        ),
        file(
            "python-dateutil-2.8.2.tar.gz.asc",
            "2021-07-08T10:00:00Z",
            &json!(false)
        ),
    ]);
    assert_eq!(
        json_page(&project(
            "1.1",
            &["2.8.0", "2.8.1", "2.8.2", "2.9.0rc1", "3.0"],
            &files
        )),
        Ok(owned(&[
            ("2.8.2", Some("2021-07-08T09:00:00.123456Z")),
            ("2.9.0rc1", Some("2024-02-29T10:00:00Z")),
        ]))
    );
}

#[test]
fn a_file_without_an_upload_time_leaves_its_version_untimed() {
    let body = json!({
        "meta": {"api-version": "1.1"},
        "versions": ["1.0", "2.0"],
        "files": [
            {"filename": "pkg-1.0.tar.gz", "url": "u", "hashes": {}},
            {"filename": "pkg-2.0.tar.gz", "url": "u", "hashes": {}, "upload-time": null},
            {"filename": "pkg-2.0-py3-none-any.whl", "url": "u", "hashes": {}, "upload-time": "2026-01-01T00:00:00Z", "yanked": null},
        ],
    })
    .to_string();
    assert_eq!(
        json_page(&body),
        Ok(owned(&[
            ("1.0", None),
            ("2.0", Some("2026-01-01T00:00:00Z"))
        ]))
    );
}

#[test]
fn a_file_is_of_the_longest_listed_version_its_name_holds_after_a_hyphen() {
    let named: BTreeMap<String, &str> = [("1.0", "1.0"), ("1.0.1", "1.0.1"), ("2.0rc1", "2.0RC1")]
        .into_iter()
        .map(|(lower, version)| (lower.to_owned(), version))
        .collect();
    assert_eq!(listed_in("pkg-1.0.1.tar.gz", &named), Some("1.0.1"));
    assert_eq!(listed_in("pkg-1.0.zip", &named), Some("1.0"));
    assert_eq!(listed_in("pkg-1.0-py3-none-any.whl", &named), Some("1.0"));
    assert_eq!(listed_in("Pkg-2.0RC1.TAR.GZ", &named), Some("2.0RC1"));
    assert_eq!(listed_in("pkg-1.0-py2.7.egg", &named), Some("1.0"));
    assert_eq!(listed_in("pkg-3.0.tar.gz", &named), None);
    assert_eq!(listed_in("pkg-1.0.tar.gz.asc", &named), None);
    assert_eq!(listed_in("1.0.tar.gz", &named), None);
}

#[test]
fn without_a_list_a_file_writes_its_version_after_the_project_s_name() {
    for (filename, version) in [
        ("python-dateutil-2.8.2.tar.gz", Some("2.8.2")),
        ("python_dateutil-2.8.2-py2.py3-none-any.whl", Some("2.8.2")),
        ("Python.Dateutil-2.9.0rc1.zip", Some("2.9.0rc1")),
        ("python_dateutil-1.0-py2.7.egg", Some("1.0")),
        ("python-dateutil-1.0-1.tar.gz", Some("1.0-1")),
        ("python-dateutil-.tar.gz", None),
        ("python-dateutil.tar.gz", None),
        ("dateutil-1.0.tar.gz", None),
        ("python-dateutil-1.0.tar.gz.asc", None),
    ] {
        assert_eq!(
            written_in(filename, "Python_Dateutil").as_deref(),
            version,
            "{filename}"
        );
    }
}

#[test]
fn an_index_of_another_major_version_or_of_no_version_is_not_read() {
    let files = json!([file(
        "pkg-1.0.tar.gz",
        "2026-01-01T00:00:00Z",
        &json!(false)
    )]);
    for api_version in ["2.0", "1", "one", "1.x", ""] {
        assert_eq!(
            read("pkg", SIMPLE_JSON, &project(api_version, &["1.0"], &files)),
            Err(Kind::UnknownFormat),
            "{api_version}"
        );
    }
    for api_version in ["1.0", "1.4"] {
        assert_eq!(
            read("pkg", SIMPLE_JSON, &project(api_version, &["1.0"], &files)),
            Ok(owned(&[("1.0", Some("2026-01-01T00:00:00Z"))])),
            "{api_version}"
        );
    }
    let unversioned = json!({"meta": {"api-version": "1.0"}, "files": [
        {"filename": "pkg-1.0.tar.gz", "url": "u", "hashes": {}},
        {"filename": "pkg-1.0-py3-none-any.whl", "url": "u", "hashes": {}, "yanked": true},
        {"filename": "pkg-2.0-py3-none-any.whl", "url": "u", "hashes": {}, "yanked": true},
    ]})
    .to_string();
    assert_eq!(
        read("pkg", SIMPLE_JSON, &unversioned),
        Ok(owned(&[("1.0", None)]))
    );
    assert_eq!(
        read("pkg", SIMPLE_JSON, r#"{"meta": {}, "files": []}"#),
        Err(Kind::Malformed)
    );
    assert_eq!(read("pkg", SIMPLE_JSON, "[]"), Err(Kind::Malformed));
}

#[test]
fn a_page_is_read_as_the_media_type_it_answers_with() {
    let html = r#"<!DOCTYPE html>
<html lang="en">
  <head>
    <meta name="pypi:repository-version" content="1.4">
<meta name="pypi:project-status" content="active">    <title>Links for six</title>
  </head>
  <body>
    <h1>Links for six</h1>
<a href="https://files.example/six-1.16.0.tar.gz#sha256=00" >six-1.16.0.tar.gz</a><br />
<a href="https://files.example/six-1.16.0-py2.py3-none-any.whl#sha256=00" data-requires-python="&gt;=2.7" >six-1.16.0-py2.py3-none-any.whl</a><br />
<a href="https://files.example/six-1.17.0.tar.gz#sha256=00" data-yanked="" >six-1.17.0.tar.gz</a><br />
<a href="https://files.example/six-2.0.tar.gz#sha256=00" data-yanked="broken" >six-2.0.tar.gz</a><br />
</body>
</html>"#;
    for media in [
        "text/html",
        "text/html; charset=utf-8",
        "application/vnd.pypi.simple.v1+html",
        "application/vnd.pypi.simple.latest+html",
    ] {
        assert_eq!(
            read("six", media, html),
            Ok(owned(&[("1.16.0", None)])),
            "{media}"
        );
    }
    let bare = r#"<a href="six-1.0.tar.gz">six-1.0.tar.gz</a>"#;
    assert_eq!(read("six", "text/html", bare), Ok(owned(&[("1.0", None)])));
    let later =
        r#"<meta name="pypi:repository-version" content="2.0"><a href="x">six-1.0.tar.gz</a>"#;
    assert_eq!(read("six", "text/html", later), Err(Kind::UnknownFormat));
    let unclosed = "<a href=\"x\">six-1.0.tar.gz";
    assert_eq!(
        read("six", "text/html", unclosed),
        Ok(owned(&[("1.0", None)]))
    );
    let cut = "<a href=\"x\">six-1.0.tar.gz</a><a href=\"y";
    assert_eq!(read("six", "text/html", cut), Err(Kind::Malformed));
    let answer = response(200, &[("Content-Type", "text/html")], "");
    assert_eq!(
        found("six", &answer, &[0xff, 0xfe]).unwrap_err().reason(),
        Kind::Malformed
    );
    for media in ["application/vnd.pypi.simple.v2+json", "nonsense"] {
        assert_eq!(
            read("six", media, "{}"),
            Err(Kind::UnknownFormat),
            "{media}"
        );
    }
    let unnamed = response(200, &[], "{}");
    assert_eq!(
        found("six", &unnamed, b"{}").unwrap_err().reason(),
        Kind::UnknownFormat
    );
}

#[test]
fn a_page_answered_as_plain_json_is_read_where_it_is_the_project_s_own() {
    let files = json!([file(
        "python-dateutil-1.0.tar.gz",
        "2026-01-01T00:00:00Z",
        &json!(false)
    )]);
    let own = project("1.1", &["1.0"], &files);
    for media in [
        "application/json",
        "application/json; charset=utf-8",
        "Application/JSON",
    ] {
        assert_eq!(
            read("Python_Dateutil", media, &own),
            Ok(owned(&[("1.0", Some("2026-01-01T00:00:00Z"))])),
            "{media}"
        );
    }
    let spelled = own.replace(r#""name":"python-dateutil""#, r#""name":"Python.Dateutil""#);
    assert_ne!(spelled, own);
    assert!(read("python-dateutil", "application/json", &spelled).is_ok());
    // Another project's page, another version's, and what is no page.
    assert_eq!(
        read("six", "application/json", &own),
        Err(Kind::UnknownFormat)
    );
    let later = project("2.0", &["1.0"], &files);
    let unnamed = json!({"meta": {"api-version": "1.1"}, "files": files}).to_string();
    let misnamed = json!({"meta": {"api-version": "1.1"}, "name": 7, "files": []}).to_string();
    for body in [
        later.as_str(),
        unnamed.as_str(),
        misnamed.as_str(),
        r#"{"name": "python-dateutil", "files": []}"#,
        r#"{"meta": {"api-version": "1.1"}, "name": "python-dateutil"}"#,
        r#"{"message": "not here"}"#,
        "{",
    ] {
        assert_eq!(
            read("python-dateutil", "application/json", body),
            Err(Kind::UnknownFormat),
            "{body}"
        );
    }
}
