//! D31: the capsule, not just the custody client, sees the original certificate.
use super::*;
use fetch::{FetchCommand, FetchUpdate};
use mere_resident::test_custody::PairedApps;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(20);

fn capsule(client: &rcgen::Certificate) -> (String, std::thread::JoinHandle<()>) {
    let server = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let mut roots = RootCertStore::empty();
    let expected = client.der().clone();
    roots.add(expected.clone()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
        Arc::new(roots),
        provider.clone(),
    )
    .build()
    .unwrap();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![server.cert.der().clone()],
            rustls::pki_types::PrivateKeyDer::Pkcs8(server.signing_key.serialize_der().into()),
        )
        .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = format!("gemini://{}/private", listener.local_addr().unwrap());
    let url = address.clone();
    let thread = std::thread::spawn(move || {
        for _ in 0..2 {
            let deadline = Instant::now() + TIMEOUT;
            let socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e)
                        if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline =>
                    {
                        std::thread::sleep(Duration::from_millis(10))
                    },
                    Err(error) => panic!("accept local Gemini request: {error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            socket.set_write_timeout(Some(TIMEOUT)).unwrap();
            let mut stream =
                StreamOwned::new(ServerConnection::new(config.clone()).unwrap(), socket);
            let mut request = vec![0; url.len() + 2];
            stream.read_exact(&mut request).unwrap();
            assert_eq!(request, format!("{url}\r\n").as_bytes());
            assert!(stream.conn.peer_certificates().unwrap()[0] == expected);
            stream
                .write_all(b"20 text/gemini\r\n# Welcome\r\n")
                .unwrap();
            stream.conn.send_close_notify();
            stream.flush().unwrap();
        }
    });
    (address, thread)
}

fn visit(url: &str, root: &RootIdentity, bindings: &GeminiIdentityBindings) {
    let (worker, updates) = fetch::spawn_fetcher(Arc::new(|| {}));
    let identity = bindings.identity_for(root, url).unwrap().unwrap();
    assert!(worker.command(FetchCommand::Page {
        request: fetch::next_fetch_request_id(),
        url: url.to_owned(),
        identity: Some(identity),
        visit: fetch::Visit::Open,
        asker: Default::default(),
    }));
    loop {
        if let FetchUpdate::Page(page) = updates.recv_timeout(TIMEOUT).unwrap() {
            assert_eq!(page.result.unwrap().body.trim(), "# Welcome");
            break;
        }
    }
    worker.join().unwrap();
}

#[test]
fn an_imported_gemini_login_opens_the_same_capsule_on_a_joined_machine() {
    let pair = PairedApps::new(42);
    let (owner, joined) = pair.connect(
        crate::identity::CUSTODY_APP,
        crate::identity::app_declaration(),
    );
    let owner = RootIdentity::Custody(owner);
    let joined = RootIdentity::Custody(joined);
    let key = KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap();
    let cert = CertificateParams::new(vec!["guest.example".into()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let login = import::decode(cert.pem().as_bytes(), key.serialize_pem().as_bytes()).unwrap();
    let (url, server) = capsule(&cert);
    let mut a = GeminiIdentityBindings::default();
    let mut b = GeminiIdentityBindings::default();
    fetch::install_in_memory_smolweb_tofu();
    a.import_login(&owner, &url, login).unwrap();
    visit(&url, &owner, &a);
    assert_eq!(pair.pass_keys(false).unwrap(), 1);
    assert!(b.identity_for(&joined, &url).unwrap().is_none());
    b.bind(&joined, &url).unwrap();
    visit(&url, &joined, &b);
    server.join().unwrap();

    // D18: the old credential was disclosed. Removal must instead protect
    // every subsequent login, even if a newer sealed copy is replayed here.
    pair.remove_joiner();
    let later = "gemini://after-removal.example/";
    a.bind(&owner, later).unwrap();
    assert!(a.identity_for(&owner, later).unwrap().is_some());
    assert!(pair.pass_keys(false).is_err());
    let label = salt(&capsule_origin(later).unwrap());
    if let Ok(state) = joined.shared_key(&label, SharedKeyAct::Look) {
        assert!(state.public_key.is_none() && state.rivals.is_empty());
    }
}
