//! Disposable local-only probes for Reqwest DNS overrides and redirects.
//!
//! This prototype is not a production fetcher and does not authorize public URLs.

#[cfg(test)]
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

#[cfg(test)]
use rcgen::generate_simple_self_signed;
#[cfg(test)]
use reqwest::{Client, redirect::Policy};
#[cfg(test)]
use rustls::crypto::ring;
#[cfg(test)]
use rustls::{RootCertStore, ServerConfig};
#[cfg(test)]
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
#[cfg(test)]
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
#[cfg(test)]
use tokio_rustls::TlsAcceptor;

const HOST: &str = "pin-probe.test";
#[cfg(test)]
const FIXTURE_IP: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
#[cfg(test)]
const FIXTURE_PORT: u16 = 80;
#[cfg(test)]
const TLS_FIXTURE_PORT: u16 = 443;
#[cfg(test)]
const MAX_REQUEST_BYTES: usize = 8192;
#[cfg(test)]
static TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[cfg(test)]
struct FixedResolver {
    answers: Vec<SocketAddr>,
    calls: Arc<AtomicUsize>,
    delay: Duration,
}

#[cfg(test)]
impl reqwest::dns::Resolve for FixedResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let answers = if name.as_str() == HOST {
            self.answers.clone()
        } else {
            Vec::new()
        };
        let delay = self.delay;
        Box::pin(async move {
            tokio::time::sleep(delay).await;
            Ok(Box::new(answers.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

#[cfg(test)]
#[derive(Clone, Default, Debug, PartialEq, Eq)]
struct Observation {
    response_bytes_sent: Vec<usize>,
    accepted_local_addrs: Vec<SocketAddr>,
    accepted_client_peers: Vec<SocketAddr>,
    tls_handshakes: Vec<bool>,
    local_addrs: Vec<SocketAddr>,
    client_peers: Vec<SocketAddr>,
    hosts: Vec<String>,
    targets: Vec<String>,
}

#[cfg(test)]
struct Fixture {
    addr: SocketAddr,
    observation: Arc<Mutex<Observation>>,
    worker: Option<tokio::task::JoinHandle<()>>,
}

#[cfg(test)]
impl Fixture {
    async fn start(
        port: u16,
        tls: Option<Arc<ServerConfig>>,
        response: Vec<u8>,
        response_delay: Duration,
        response_chunk_size: usize,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind((FIXTURE_IP, port))
            .await
            .map_err(|error| format!("bind fixture at {FIXTURE_IP}:{port}: {error}"))?;
        let addr = listener
            .local_addr()
            .map_err(|error| format!("read fixture address: {error}"))?;
        let observation = Arc::new(Mutex::new(Observation::default()));
        let observed = Arc::clone(&observation);
        let worker = tokio::spawn(async move {
            let Ok((mut stream, client_peer)) = listener.accept().await else {
                return;
            };
            let Ok(local_addr) = stream.local_addr() else {
                return;
            };
            if let Ok(mut observed) = observed.lock() {
                observed.accepted_local_addrs.push(local_addr);
                observed.accepted_client_peers.push(client_peer);
            }
            if let Some(tls_config) = tls {
                let acceptor = TlsAcceptor::from(tls_config);
                let stream = acceptor.accept(stream).await;
                if let Ok(mut observed) = observed.lock() {
                    observed.tls_handshakes.push(stream.is_ok());
                }
                let Ok(mut stream) = stream else {
                    return;
                };
                respond(
                    &mut stream,
                    local_addr,
                    client_peer,
                    &response,
                    response_delay,
                    response_chunk_size,
                    &observed,
                )
                .await;
            } else {
                respond(
                    &mut stream,
                    local_addr,
                    client_peer,
                    &response,
                    response_delay,
                    response_chunk_size,
                    &observed,
                )
                .await;
            }
        });
        Ok(Self {
            addr,
            observation,
            worker: Some(worker),
        })
    }

    fn observation(&self) -> Result<Observation, String> {
        self.observation
            .lock()
            .map(|observation| observation.clone())
            .map_err(|_| "fixture observation poisoned".into())
    }

    async fn finish(mut self) -> Result<Observation, String> {
        let worker = self
            .worker
            .take()
            .ok_or_else(|| "fixture worker already joined".to_owned())?;
        tokio::time::timeout(Duration::from_secs(3), worker)
            .await
            .map_err(|_| "fixture did not finish in time".to_owned())?
            .map_err(|error| format!("fixture task failed: {error}"))?;
        self.observation()
    }
}

#[cfg(test)]
async fn respond<S: AsyncReadExt + AsyncWriteExt + Unpin>(
    stream: &mut S,
    local_addr: SocketAddr,
    client_peer: SocketAddr,
    response: &[u8],
    response_delay: Duration,
    response_chunk_size: usize,
    observation: &Arc<Mutex<Observation>>,
) {
    let mut request = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        let Ok(count) = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut chunk)).await
        else {
            return;
        };
        let Ok(count) = count else { return };
        if count == 0 {
            return;
        }
        request.extend_from_slice(&chunk[..count]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if request.len() > MAX_REQUEST_BYTES {
            return;
        }
    }

    let request = String::from_utf8_lossy(&request);
    let mut lines = request.lines();
    let target = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .map(str::to_owned);
    let host = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("host")
            .then(|| value.trim().to_owned())
    });
    if let Ok(mut observed) = observation.lock() {
        observed.local_addrs.push(local_addr);
        observed.client_peers.push(client_peer);
        if let Some(host) = host {
            observed.hosts.push(host);
        }
        if let Some(target) = target {
            observed.targets.push(target);
        }
    }
    tokio::time::sleep(response_delay).await;
    let mut bytes_sent = 0usize;
    for chunk in response.chunks(response_chunk_size.max(1)) {
        match stream.write_all(chunk).await {
            Ok(()) => {
                bytes_sent = bytes_sent.saturating_add(chunk.len());
                tokio::task::yield_now().await;
            }
            Err(_) => break,
        }
    }
    if let Ok(mut observed) = observation.lock() {
        observed.response_bytes_sent.push(bytes_sent);
    }
}

#[cfg(test)]
fn resolver_for(addr: SocketAddr) -> (Arc<dyn reqwest::dns::Resolve>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    (
        Arc::new(FixedResolver {
            answers: vec![addr],
            calls: Arc::clone(&calls),
            delay: Duration::ZERO,
        }),
        calls,
    )
}

#[cfg(test)]
fn delayed_resolver_for(
    addr: SocketAddr,
    delay: Duration,
) -> (Arc<dyn reqwest::dns::Resolve>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    (
        Arc::new(FixedResolver {
            answers: vec![addr],
            calls: Arc::clone(&calls),
            delay,
        }),
        calls,
    )
}

#[cfg(test)]
fn client_for(
    resolver: Arc<dyn reqwest::dns::Resolve>,
    roots: Option<RootCertStore>,
) -> Result<Client, reqwest::Error> {
    let mut builder = Client::builder()
        .dns_resolver2(resolver)
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(4));
    if let Some(roots) = roots {
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("ring provider supports safe TLS protocol versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        builder = builder.use_preconfigured_tls(tls);
    }
    builder.build()
}

#[cfg(test)]
fn server_identity(host: &str) -> Result<(Arc<ServerConfig>, CertificateDer<'static>), String> {
    let identity = generate_simple_self_signed(vec![host.to_owned()])
        .map_err(|error| format!("generate local {host} test identity: {error}"))?;
    let certificate = CertificateDer::from(identity.cert.der().clone());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(identity.key_pair.serialize_der()));
    let server = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|error| format!("select safe local TLS protocol versions: {error}"))?
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key)
        .map_err(|error| format!("configure local TLS fixture: {error}"))?;
    Ok((Arc::new(server), certificate))
}

#[cfg(test)]
fn fixture_tls() -> Result<(Arc<ServerConfig>, RootCertStore), String> {
    let (server, certificate) = server_identity(HOST)?;
    let mut roots = RootCertStore::empty();
    roots
        .add(certificate)
        .map_err(|error| format!("trust local TLS identity: {error}"))?;
    Ok((server, roots))
}

#[cfg(test)]
fn trust_certificates(certs: impl IntoIterator<Item = CertificateDer<'static>>) -> RootCertStore {
    let mut roots = RootCertStore::empty();
    for certificate in certs {
        roots.add(certificate).expect("add local test root");
    }
    roots
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn connect_timeout_cancels_delayed_local_resolution_before_socket_connect() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let fixture = Fixture::start(FIXTURE_PORT, None, Vec::new(), Duration::ZERO, 1024)
        .await
        .expect("bind loopback fixture");
    let expected_peer = fixture.addr;
    let (resolver, calls) = delayed_resolver_for(expected_peer, Duration::from_millis(200));
    let client = Client::builder()
        .dns_resolver2(resolver)
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_millis(30))
        .timeout(Duration::from_secs(1))
        .build()
        .expect("build client with bounded DNS/connect timeout");
    let result = client
        .get(format!("http://{HOST}:{FIXTURE_PORT}/delayed-dns"))
        .send()
        .await;
    assert!(result.is_err(), "delayed DNS resolution must time out");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let observation = fixture
        .observation()
        .expect("read empty fixture observation");
    assert!(observation.accepted_local_addrs.is_empty());
    assert!(observation.targets.is_empty());
    drop(fixture);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn response_timeout_cancels_a_slow_loopback_response() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec();
    let fixture = Fixture::start(
        FIXTURE_PORT,
        None,
        response,
        Duration::from_millis(250),
        1024,
    )
    .await
    .expect("bind slow-response loopback fixture");
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = Client::builder()
        .dns_resolver2(resolver)
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(1))
        .timeout(Duration::from_millis(50))
        .build()
        .expect("build short-timeout loopback client");
    let result = client
        .get(format!("http://{HOST}:{FIXTURE_PORT}/slow"))
        .send()
        .await;
    assert!(result.is_err(), "slow response must exceed total timeout");
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    let observed = fixture.finish().await.expect("join slow fixture");
    assert_eq!(observed.local_addrs, vec![expected_peer]);
    assert_eq!(observed.hosts, vec![HOST.to_owned()]);
    assert_eq!(observed.targets, vec!["/slow"]);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn wire_byte_limit_stops_before_entire_loopback_body_is_sent() {
    use futures_util::StreamExt;

    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    const BODY_SIZE: usize = 4096;
    const CHUNK_SIZE: usize = 64;
    const RESPONSE_LIMIT: usize = 256;

    let body = vec![b'x'; BODY_SIZE];
    let mut response =
        format!("HTTP/1.1 200 OK\r\nContent-Length: {BODY_SIZE}\r\nConnection: close\r\n\r\n")
            .into_bytes();
    response.extend_from_slice(&body);
    let fixture = Fixture::start(FIXTURE_PORT, None, response, Duration::ZERO, CHUNK_SIZE)
        .await
        .expect("bind oversized-body loopback fixture");
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = client_for(resolver, None).expect("build bounded loopback client");
    let response = client
        .get(format!("http://{HOST}:{FIXTURE_PORT}/oversized"))
        .send()
        .await
        .expect("request loopback oversized fixture");

    let mut stream = response.bytes_stream();
    let mut body_bytes = Vec::with_capacity(RESPONSE_LIMIT);
    let mut exceeded_limit = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.expect("read loopback response chunk");
        if body_bytes.len().saturating_add(chunk.len()) > RESPONSE_LIMIT {
            exceeded_limit = true;
            break;
        }
        body_bytes.extend_from_slice(&chunk);
    }
    drop(stream);

    assert!(
        exceeded_limit,
        "fixture response must exceed the test-only wire cap"
    );
    assert!(body_bytes.len() <= RESPONSE_LIMIT);
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    let observed = fixture.finish().await.expect("join oversized-body fixture");
    assert_eq!(observed.local_addrs, vec![expected_peer]);
    assert_eq!(observed.targets, vec!["/oversized"]);
    assert_eq!(observed.response_bytes_sent.len(), 1);
    assert!(observed.response_bytes_sent[0] < BODY_SIZE);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn no_proxy_clears_explicit_proxy_configuration() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec();
    let fixture = Fixture::start(FIXTURE_PORT, None, response, Duration::ZERO, 1024)
        .await
        .expect("bind loopback-only proxy test fixture");
    let expected_peer = fixture.addr;
    assert!(expected_peer.ip().is_loopback());
    assert_eq!(expected_peer.port(), FIXTURE_PORT);
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = Client::builder()
        .proxy(reqwest::Proxy::all("http://127.0.0.1:9").expect("proxy URL"))
        .dns_resolver2(resolver)
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(4))
        .build()
        .expect("build client with explicit proxy cleared");
    let destination = format!("http://{HOST}:{FIXTURE_PORT}/proxy-test");
    let response = client
        .get(destination)
        .send()
        .await
        .expect("no_proxy must route only to the loopback fixture");
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    assert_eq!(response.remote_addr(), Some(expected_peer));
    assert_eq!(
        response.text().await.expect("read local fixture response"),
        "ok"
    );
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    let observed = fixture.finish().await.expect("join loopback fixture");
    assert_eq!(observed.local_addrs, vec![expected_peer]);
    assert_eq!(observed.hosts, vec![HOST.to_owned()]);
    assert_eq!(observed.targets, vec!["/proxy-test"]);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn resolver_override_reaches_loopback_peer_and_preserves_http_authority() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec();
    let fixture = Fixture::start(FIXTURE_PORT, None, response, Duration::ZERO, 1024)
        .await
        .unwrap_or_else(|error| panic!("local fixture setup failed: {error}"));
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = client_for(resolver, None).expect("build local-only Reqwest client");
    let url = format!("http://{HOST}:{FIXTURE_PORT}/pinned?b=2&a=1");
    let reply = client
        .get(url)
        .send()
        .await
        .unwrap_or_else(|error| panic!("send to local fixture failed: {error}"));
    let status = reply.status();
    let peer = reply.remote_addr();
    let body = reply.text().await.expect("read loopback response");
    let observed = fixture
        .finish()
        .await
        .unwrap_or_else(|error| panic!("read fixture observation: {error}"));

    assert_eq!(status, reqwest::StatusCode::OK);
    assert_eq!(peer, Some(expected_peer));
    assert_eq!(body, "ok");
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(observed.local_addrs, vec![expected_peer]);
    assert_eq!(observed.client_peers.len(), 1);
    assert!(observed.client_peers[0].ip().is_loopback());
    assert_eq!(observed.hosts, vec![HOST.to_owned()]);
    assert_eq!(observed.targets, vec!["/pinned?b=2&a=1"]);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn redirect_policy_none_returns_fixture_redirect_without_following() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let response = b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
    let fixture = Fixture::start(FIXTURE_PORT, None, response, Duration::ZERO, 1024)
        .await
        .unwrap_or_else(|error| panic!("local fixture setup failed: {error}"));
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = client_for(resolver, None).expect("build local-only Reqwest client");
    let url = format!("http://{HOST}:{FIXTURE_PORT}/redirect");
    let reply = client
        .get(url)
        .send()
        .await
        .unwrap_or_else(|error| panic!("send to local redirect fixture: {error}"));
    let status = reply.status();
    let peer = reply.remote_addr();
    let _body = reply.text().await.expect("read redirect response");
    let observed = fixture
        .finish()
        .await
        .unwrap_or_else(|error| panic!("read fixture observation: {error}"));

    assert_eq!(status, reqwest::StatusCode::FOUND);
    assert_eq!(peer, Some(expected_peer));
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(observed.local_addrs, vec![expected_peer]);
    assert_eq!(observed.client_peers.len(), 1);
    assert!(observed.client_peers[0].ip().is_loopback());
    assert_eq!(observed.hosts, vec![HOST.to_owned()]);
    assert_eq!(observed.targets, vec!["/redirect"]);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn tls_uses_original_hostname_when_tcp_resolves_to_pinned_loopback() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (server_tls, roots) =
        fixture_tls().unwrap_or_else(|error| panic!("build local TLS fixture: {error}"));
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec();
    let fixture = Fixture::start(
        TLS_FIXTURE_PORT,
        Some(server_tls),
        response,
        Duration::ZERO,
        1024,
    )
    .await
    .unwrap_or_else(|error| panic!("start local TLS fixture: {error}"));
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = client_for(resolver, Some(roots)).expect("build pinned TLS client");
    let url = format!("https://{HOST}:{TLS_FIXTURE_PORT}/tls-probe");
    let reply = client
        .get(url)
        .send()
        .await
        .unwrap_or_else(|error| panic!("TLS request to local fixture: {error}"));

    let status = reply.status();
    let peer = reply.remote_addr();
    let body = reply.text().await.expect("read local TLS response");
    let observed = fixture
        .finish()
        .await
        .unwrap_or_else(|error| panic!("read TLS fixture observation: {error}"));

    assert_eq!(status, reqwest::StatusCode::OK);
    assert_eq!(peer, Some(expected_peer));
    assert_eq!(body, "ok");
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(observed.local_addrs, vec![expected_peer]);
    assert_eq!(observed.client_peers.len(), 1);
    assert!(observed.client_peers[0].ip().is_loopback());
    assert_eq!(observed.hosts, vec![HOST.to_owned()]);
    assert_eq!(observed.targets, vec!["/tls-probe"]);
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn tls_rejects_certificate_for_wrong_hostname_before_http_request() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (server, wrong_host_cert) = server_identity("wrong-probe.test")
        .unwrap_or_else(|error| panic!("build wrong-host TLS fixture: {error}"));
    let roots = trust_certificates([wrong_host_cert]);
    let fixture = Fixture::start(
        TLS_FIXTURE_PORT,
        Some(server),
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec(),
        Duration::ZERO,
        1024,
    )
    .await
    .expect("bind wrong-host TLS fixture");
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = client_for(resolver, Some(roots)).expect("build wrong-host test client");
    let result = client
        .get(format!("https://{HOST}:{TLS_FIXTURE_PORT}/wrong-host"))
        .send()
        .await;
    assert!(result.is_err(), "wrong-host certificate must be rejected");
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    let observed = fixture.finish().await.expect("join wrong-host TLS fixture");
    assert_eq!(observed.accepted_local_addrs, vec![expected_peer]);
    assert_eq!(observed.accepted_client_peers.len(), 1);
    assert!(observed.accepted_client_peers[0].ip().is_loopback());
    assert_eq!(observed.tls_handshakes, vec![false]);
    assert!(observed.local_addrs.is_empty());
    assert!(
        observed.hosts.is_empty(),
        "TLS rejection must happen before HTTP request"
    );
    assert!(
        observed.targets.is_empty(),
        "HTTP request must not reach fixture"
    );
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread")]
async fn tls_rejects_certificate_from_untrusted_local_authority_before_http_request() {
    let _guard = TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (server, server_cert) =
        server_identity(HOST).unwrap_or_else(|error| panic!("build TLS fixture identity: {error}"));
    let (_untrusted_authority, untrusted_cert) = server_identity("untrusted-authority.test")
        .unwrap_or_else(|error| panic!("build untrusted test authority: {error}"));
    let roots = trust_certificates([untrusted_cert]);
    let fixture = Fixture::start(
        TLS_FIXTURE_PORT,
        Some(server),
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec(),
        Duration::ZERO,
        1024,
    )
    .await
    .expect("bind untrusted-certificate TLS fixture");
    let expected_peer = fixture.addr;
    let (resolver, resolve_calls) = resolver_for(expected_peer);
    let client = client_for(resolver, Some(roots)).expect("build untrusted-root test client");
    let result = client
        .get(format!("https://{HOST}:{TLS_FIXTURE_PORT}/untrusted-root"))
        .send()
        .await;
    assert!(result.is_err(), "untrusted certificate must be rejected");
    assert_eq!(resolve_calls.load(Ordering::SeqCst), 1);
    let observed = fixture.finish().await.expect("join untrusted TLS fixture");
    assert_eq!(observed.accepted_local_addrs, vec![expected_peer]);
    assert_eq!(observed.accepted_client_peers.len(), 1);
    assert!(observed.accepted_client_peers[0].ip().is_loopback());
    assert_eq!(observed.tls_handshakes, vec![false]);
    assert!(observed.local_addrs.is_empty());
    assert!(
        observed.hosts.is_empty(),
        "TLS rejection must happen before HTTP request"
    );
    assert!(
        observed.targets.is_empty(),
        "HTTP request must not reach fixture"
    );
    assert!(!server_cert.is_empty());
}
