//! The client passes the suite every client passes, against a service on
//! loopback that answers each path as `lunarlight-egress`'s
//! `tests/hosted/service.mjs` does, which the clients inside a host are held
//! to.

#[cfg(test)]
mod conformance {
    use std::io;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use lunarlight_egress::{Egress, Policy};
    use lunarlight_egress_reqwest::{BuildError, ReqwestHttp, SystemResolver, client};
    use lunarlight_testkit::conformance::{HeaderBytes, HttpPeer, http_conformance};
    use tokio::io::{
        AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader, copy, sink,
    };
    use tokio::net::{TcpListener, TcpStream};
    use tokio::time::sleep;

    /// A request, as far as an answer tells it.
    struct Asked {
        method: String,
        target: String,
        authorization: String,
        length: String,
        body: Vec<u8>,
    }

    /// The request `connection` carries.
    async fn asked(connection: &mut BufReader<TcpStream>) -> io::Result<Asked> {
        let mut line = String::new();
        connection.read_line(&mut line).await?;
        let mut words = line.split(' ').map(str::to_owned);
        let (method, target) = (words.next().unwrap(), words.next().unwrap());
        let (mut authorization, mut length) = ("undefined".to_owned(), "0".to_owned());
        loop {
            let mut line = String::new();
            connection.read_line(&mut line).await?;
            let Some((name, value)) = line.trim_end().split_once(": ") else {
                break;
            };
            match name.to_ascii_lowercase().as_str() {
                "authorization" => value.clone_into(&mut authorization),
                "content-length" => value.clone_into(&mut length),
                _ => {}
            }
        }
        let mut body = vec![0; length.parse().unwrap()];
        connection.read_exact(&mut body).await?;
        Ok(Asked {
            method,
            target,
            authorization,
            length,
            body,
        })
    }

    /// The start of an answer of `status`, whose `headers` each end their
    /// line, over a connection that ends with it.
    fn head(status: &str, headers: &str) -> Vec<u8> {
        format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n").into_bytes()
    }

    /// Writes `part` to `connection` `times` times, `pause` before each.
    async fn dripped(
        connection: &mut TcpStream,
        part: &[u8],
        times: usize,
        pause: Duration,
    ) -> io::Result<()> {
        for _ in 0..times {
            sleep(pause).await;
            connection.write_all(part).await?;
        }
        Ok(())
    }

    /// Answers the one request of `connection` the way its path asks, and
    /// counts in `left` an answer without end that was given up on. What ends
    /// an answer whose length is not said is the end of its connection.
    async fn answered(connection: TcpStream, left: Arc<AtomicU32>) -> io::Result<()> {
        connection.set_nodelay(true)?;
        let mut connection = BufReader::new(connection);
        let asked = asked(&mut connection).await?;
        let mut connection = connection.into_inner();
        let path = asked.target.split(['/', '?']).nth(1).unwrap();
        let (status, headers) = match path {
            "echo" => {
                let Asked {
                    method,
                    target,
                    authorization,
                    length,
                    body,
                } = &asked;
                let mut said = format!("{method} {target} {authorization} {length} ").into_bytes();
                said.extend(body);
                let length = said.len();
                // A value past ASCII goes out as its Latin-1 byte.
                let mut answer = b"HTTP/1.1 201 Created\r\nX-Note: caf\xe9\r\n".to_vec();
                let rest =
                    format!("X-Test: yes\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n");
                answer.extend(rest.into_bytes());
                answer.extend(said);
                return connection.write_all(&answer).await;
            }
            "broken" => return Ok(()),
            "silent" => {
                // Until whoever reads it hangs up.
                copy(&mut connection, &mut sink()).await?;
                return Ok(());
            }
            "moved" => ("302 Found", "Location: /echo\r\nContent-Length: 10\r\n"),
            "said" => ("200 OK", "Content-Length: 12\r\n"),
            // A mebibyte announced, six bytes sent, and the connection dropped.
            "cut" => ("200 OK", "Content-Length: 1048576\r\n"),
            "empty" => ("204 No Content", ""),
            _ => ("200 OK", ""),
        };
        connection.write_all(&head(status, headers)).await?;
        if asked.method == "HEAD" {
            return Ok(());
        }
        match path {
            "moved" => connection.write_all(b"over there").await,
            "said" => connection.write_all(b"abcdefghijkl").await,
            "unsaid" => {
                connection.write_all(b"abcdef").await?;
                dripped(&mut connection, b"ghijkl", 1, Duration::from_millis(50)).await
            }
            "cut" => connection.write_all(b"abcdef").await,
            "empty" => Ok(()),
            "endless" => {
                let part = vec![b'a'; 65_536];
                while connection.write_all(&part).await.is_ok() {}
                left.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
            // Without end as well, but a kibibyte a millisecond at most, so
            // that no reader comes near the most a policy lets it read within
            // the time the suite gives it.
            "torrent" => {
                let pause = Duration::from_millis(1);
                dripped(&mut connection, &[b'a'; 1024], usize::MAX, pause).await
            }
            "left" => {
                let left = left.load(Ordering::SeqCst).to_string();
                connection.write_all(left.as_bytes()).await
            }
            "dripping" => {
                let pause = Duration::from_millis(20);
                dripped(&mut connection, b"a", usize::MAX, pause).await
            }
            "stalled" => {
                connection.write_all(b"a").await?;
                copy(&mut connection, &mut sink()).await.map(drop)
            }
            // Forty bytes a fortieth of a second apart, and then its end:
            // longer in all than a reader that waits a little between two
            // parts waits, and never near that long between two.
            "trickling" => dripped(&mut connection, b"a", 40, Duration::from_millis(25)).await,
            path => panic!("the suite asks for no {path}"),
        }
    }

    /// The URL of the service, which answers for as long as the test runs.
    async fn service() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let left = Arc::new(AtomicU32::new(0));
        tokio::spawn(async move {
            loop {
                let (connection, _) = listener.accept().await.unwrap();
                // A client that hangs up ends its own connection alone.
                tokio::spawn(answered(connection, Arc::clone(&left)));
            }
        });
        format!("http://{address}")
    }

    /// The client of this crate, and the URL of its service.
    struct Native(String);

    impl HttpPeer for Native {
        type Client = Egress<ReqwestHttp, SystemResolver>;
        type Unmade = BuildError;

        fn client(&self, policy: Policy) -> Result<Option<Self::Client>, BuildError> {
            client(policy).map(Some)
        }

        fn service(&self) -> &str {
            &self.0
        }

        fn reads(&self) -> HeaderBytes {
            HeaderBytes::Latin1
        }
    }

    /// Twice, as the service counts what it was asked before.
    #[tokio::test]
    async fn the_client_passes_again_and_again() {
        let native = Native(service().await);
        for _ in 0..2 {
            assert_eq!(http_conformance().run(&native).await, Ok(()));
        }
    }
}
