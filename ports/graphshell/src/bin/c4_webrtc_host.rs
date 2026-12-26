use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use graphshell_host::carrier::projection_policy;
use graphshell_host::endpoint_catalog::ResidentEndpointCatalog;
use graphshell_host::live_endpoint::{
    ADMITTED_INTENT, LiveEndpoint, REFUSED_INTENT, SharedLiveEndpoint,
};
use graphshell_host::projection_host::{ResidentProjectionHost, admit_webrtc_catalog};
use graphshell_host::signaling::{Reply, SignalingConfig, SignalingHooks, serve_signaling};
use graphshell_host::webrtc_door::{InviteTerms, issue_invite};
use graphshell_host::webrtc_session::HostedInvite;
use notochord::{NetworkId, ProfileRef, TrustedRoot};
use ostiary::route::ResidentEndpointRoute;
use personae::{IdentityProvider, InMemoryProvider};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use webrtc_carrier::ReleaseRefV1;
use webrtc_carrier::native::{Answerer, CarrierConfig};

#[cfg(feature = "tune-peer")]
#[path = "c4_webrtc_host/tune.rs"]
mod tune;

#[cfg(feature = "distillery-chronicle-fixture")]
use distillery::{ChronicleObserver, ChronicleRevision, ResidentReceipt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Endpoint {
    LiveBoard,
    DistilleryChronicle,
    ResidentMere,
    #[cfg(feature = "tune-peer")]
    WoodshedTune,
}

impl Endpoint {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "live-board" => Ok(Self::LiveBoard),
            "distillery-chronicle" => Ok(Self::DistilleryChronicle),
            "resident-mere" => Ok(Self::ResidentMere),
            #[cfg(feature = "tune-peer")]
            "woodshed-tune" => Ok(Self::WoodshedTune),
            _ => Err(format!(
                "bad --endpoint {value}; expected live-board, distillery-chronicle, resident-mere or, with \
                 --features tune-peer, woodshed-tune"
            )),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::LiveBoard => "live board",
            Self::DistilleryChronicle => "Distillery Chronicle",
            Self::ResidentMere => "Resident divination mere",
            #[cfg(feature = "tune-peer")]
            Self::WoodshedTune => "Woodshed tune",
        }
    }
}

#[derive(Clone)]
enum FixtureEndpoint {
    LiveBoard(SharedLiveEndpoint),
    #[cfg(feature = "distillery-chronicle-fixture")]
    DistilleryChronicle,
    ResidentMere,
    #[cfg(feature = "tune-peer")]
    WoodshedTune(tune::Shown),
}

impl FixtureEndpoint {
    fn nudge(&self) -> Result<u64, &'static str> {
        match self {
            Self::LiveBoard(board) => Ok(board.with(|endpoint| endpoint.append()).0),
            Self::ResidentMere => Err("nudge is not advertised by the resident mere"),
            #[cfg(feature = "tune-peer")]
            Self::WoodshedTune(shown) => shown.nudge(),
            #[cfg(feature = "distillery-chronicle-fixture")]
            Self::DistilleryChronicle => {
                Err("nudge is unsupported by the Distillery Chronicle endpoint")
            },
        }
    }
}

const NETWORK: NetworkId = NetworkId([3; 32]);
const ROOT_AUTHORITY: [u8; 32] = [7; 32];

const DELEGATION_TTL_MS: u64 = 60 * 60 * 1000;

struct Args {
    endpoint: Endpoint,
    signal_port: u16,
    bind: IpAddr,
    advertise: Vec<IpAddr>,
    udp_port: u16,
    uses: u32,
    invite_ttl_ms: u64,
    #[cfg(feature = "tune-peer")]
    tune: tune::Files,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Args {
            endpoint: Endpoint::LiveBoard,
            signal_port: 8788,
            bind: IpAddr::from([0, 0, 0, 0]),
            advertise: Vec::new(),
            udp_port: 0,
            uses: 8,
            invite_ttl_ms: 60 * 60 * 1000,
            #[cfg(feature = "tune-peer")]
            tune: tune::Files::default(),
        };
        let mut argv = std::env::args().skip(1);
        while let Some(flag) = argv.next() {
            let mut value = || argv.next().ok_or_else(|| format!("{flag} needs a value"));
            match flag.as_str() {
                "--endpoint" => args.endpoint = Endpoint::parse(&value()?)?,
                "--signal-port" => {
                    args.signal_port = value()?.parse().map_err(|_| "bad --signal-port")?
                },
                "--bind" => args.bind = value()?.parse().map_err(|_| "bad --bind address")?,
                "--advertise" => args
                    .advertise
                    .push(value()?.parse().map_err(|_| "bad --advertise address")?),
                "--udp-port" => args.udp_port = value()?.parse().map_err(|_| "bad --udp-port")?,
                "--uses" => args.uses = value()?.parse().map_err(|_| "bad --uses")?,
                "--invite-ttl-ms" => {
                    args.invite_ttl_ms = value()?.parse().map_err(|_| "bad --invite-ttl-ms")?
                },
                #[cfg(feature = "tune-peer")]
                "--pack" => args.tune.pack = value()?.into(),
                #[cfg(feature = "tune-peer")]
                "--component" => args.tune.component = value()?.into(),
                #[cfg(feature = "tune-peer")]
                "--tune" => args.tune.tune = value()?.into(),
                #[cfg(feature = "tune-peer")]
                "--owner" => args.tune.owner = value()?,
                "--help" | "-h" => return Err(USAGE.to_string()),
                other => return Err(format!("unknown flag {other}\n\n{USAGE}")),
            }
        }
        Ok(args)
    }
}

const USAGE: &str = "c4_webrtc_host \
[--endpoint live-board|distillery-chronicle|resident-mere] [--signal-port 8788] [--bind 0.0.0.0] \
[--advertise IP]... [--udp-port 0] \
[--uses 8] [--invite-ttl-ms 3600000]\n\
woodshed-tune also needs --pack FILE --component FILE --tune FILE [--owner NAME]";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_millis() as u64
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse().map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).expect("operating system random source");
    let provider = Arc::new(InMemoryProvider::from_seed(seed));
    let host_key = provider.master_public_key().to_bytes();

    let profile = ProfileRef {
        id: "mere.base".into(),
        revision: 1,
    };
    let policy = projection_policy(
        NETWORK,
        vec![TrustedRoot {
            authority: ROOT_AUTHORITY,
            issuer: host_key,
        }],
        vec![profile.clone()],
        None,
    );

    let issue = issue_invite(
        provider.as_ref(),
        &InviteTerms::projection(
            NETWORK,
            profile,
            now_ms() + args.invite_ttl_ms,
            args.uses,
            ReleaseRefV1 {
                manifest_blake3: [0x5a; 32],
                publisher_key_id: [0x6b; 32],
            },
        ),
    )?;
    let fragment = issue.descriptor.invite.to_fragment();
    let hosted = Arc::new(Mutex::new(HostedInvite {
        invite: issue.descriptor.invite,
        redemption: issue.redemption,
    }));

    let mut catalog = ResidentEndpointCatalog::new();
    let (route, fixture_endpoint) = match args.endpoint {
        Endpoint::ResidentMere => {
            let endpoint = ostiary::app_admission::configured_app_endpoint();
            catalog.register_resumable_notifying(
                "resident.divination",
                "Resident divination mere",
                move |_context| {
                    graphshell_door::resident_mere_proxy::ResidentMereProxy::divination(
                        &endpoint,
                        graphshell::declaration::declaration(),
                    )
                },
            )?;
            (
                ResidentEndpointRoute::new("resident.divination", Duration::from_millis(250))?,
                FixtureEndpoint::ResidentMere,
            )
        },
        Endpoint::LiveBoard => {
            let board = SharedLiveEndpoint::new(LiveEndpoint::new());
            let route_board = board.clone();
            catalog.register_resumable_notifying("live", "C4 live board", move |_context| {
                Ok(route_board.clone())
            })?;
            (
                ResidentEndpointRoute::new("live", Duration::from_millis(250))?,
                FixtureEndpoint::LiveBoard(board),
            )
        },
        #[cfg(feature = "tune-peer")]
        Endpoint::WoodshedTune => {
            let shown = tune::Shown::open(&args.tune, now_ms())?;
            let owner = shown.owner.clone();
            catalog.register_resumable_notifying("woodshed.tune", "Woodshed tune", move |_| {
                Ok(owner.session())
            })?;
            (
                ResidentEndpointRoute::new("woodshed.tune", Duration::from_millis(250))?,
                FixtureEndpoint::WoodshedTune(shown),
            )
        },
        Endpoint::DistilleryChronicle => {
            #[cfg(feature = "distillery-chronicle-fixture")]
            {
                let observer = distillery_chronicle_observer()?;
                let route_observer = observer.clone();
                catalog.register_resumable_notifying(
                    "distillery.chronicle",
                    "Distillery Chronicle",
                    move |context| Ok(route_observer.endpoint(context.session().clone())),
                )?;
                (
                    ResidentEndpointRoute::new("distillery.chronicle", Duration::from_millis(250))?,
                    FixtureEndpoint::DistilleryChronicle,
                )
            }
            #[cfg(not(feature = "distillery-chronicle-fixture"))]
            {
                return Err(
                    "--endpoint distillery-chronicle requires --features distillery-chronicle-fixture"
                        .into(),
                );
            }
        },
    };
    let host = match &fixture_endpoint {
        #[cfg(feature = "tune-peer")]
        FixtureEndpoint::WoodshedTune(shown) => {
            let host =
                ResidentProjectionHost::selecting(policy.clone(), catalog, shown.selector(route));
            shown.withdraw_from(host.revocations().clone(), provider.clone());
            host
        },
        _ => ResidentProjectionHost::new(policy.clone(), route, catalog),
    };
    let host = Arc::new(Mutex::new(host));

    let signal_addr = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), args.signal_port);
    let listener = TcpListener::bind(signal_addr).await?;

    println!("graphshell C4a WebRTC host");
    println!("  endpoint      {}", args.endpoint.label());
    println!("  host key      {}", hex(&host_key));
    println!(
        "  offer         POST http://{signal_addr}/offer   (text/plain: offer SDP in, answer SDP out)"
    );
    println!("  invite        GET  http://{signal_addr}/invite  (the fragment below, as text)");
    println!("  health        GET  http://{signal_addr}/health");
    match args.endpoint {
        Endpoint::LiveBoard => println!(
            "  nudge         POST http://{signal_addr}/nudge   (append a card natively; answers the new revision)"
        ),
        Endpoint::DistilleryChronicle => println!(
            "  nudge         POST http://{signal_addr}/nudge   (unsupported by this read-only Chronicle fixture)"
        ),
        Endpoint::ResidentMere => println!("  nudge         not advertised by the resident mere"),
        #[cfg(feature = "tune-peer")]
        Endpoint::WoodshedTune => {
            println!(
                "  nudge         POST http://{signal_addr}/nudge     (the owner writes the notation)"
            );
            println!(
                "  tune          GET  http://{signal_addr}/tune      (its revision and fingerprint)"
            );
            println!(
                "  withdraw      POST http://{signal_addr}/withdraw  (every peer admitted so far)"
            );
        },
    }
    println!("  carrier bind  {}:{}", args.bind, args.udp_port);
    if args.advertise.is_empty() {
        println!(
            "  advertising   (discovered) — pass --advertise with the address the browser \
             reaches, or DTLS will time out; see the module doc"
        );
    } else {
        println!(
            "  advertising   {}",
            args.advertise
                .iter()
                .map(IpAddr::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    match args.endpoint {
        Endpoint::LiveBoard => {
            println!("  intents       admitted={ADMITTED_INTENT}");
            println!("                refused ={REFUSED_INTENT}");
        },
        Endpoint::DistilleryChronicle => {
            println!("  intents       none (read-only endpoint)");
        },
        #[cfg(feature = "tune-peer")]
        Endpoint::WoodshedTune => println!("  intents       the adapter's writes"),
        Endpoint::ResidentMere => println!(
            "  intents       resident-advertised session and archive actions (graphshell application)"
        ),
    }
    println!();
    println!("INVITE FRAGMENT (paste into the browser page):");
    println!("{fragment}");
    println!();
    println!("READY — waiting for a browser offer. Ctrl-C to stop.");

    let config = SignalingConfig {
        bind: SocketAddr::new(args.bind, args.udp_port),
        advertise: args.advertise.clone(),
        fragment,
        carrier: CarrierConfig::default(),
    };
    let nudge_endpoint = fixture_endpoint.clone();
    let hooks = SignalingHooks::joined(move |id, answerer| {
        println!("[session {id}] offer answered");
        let hosted = Arc::clone(&hosted);
        let host = Arc::clone(&host);
        let provider = Arc::clone(&provider);
        tokio::spawn(async move {
            if let Err(error) = admit_and_serve(id, answerer, hosted, host, provider).await {
                println!("[session {id}] {error}");
            }
        });
    })
    .with_route(move |method, path| {
        #[cfg(feature = "tune-peer")]
        if let FixtureEndpoint::WoodshedTune(shown) = &nudge_endpoint
            && let Some(reply) = shown.answer(method, path)
        {
            return Some(Reply::new("200 OK", reply));
        }
        (method == "POST" && path == "/nudge").then(|| match nudge_endpoint.nudge() {
            Ok(revision) => {
                println!("[nudge] changed by the host; now at revision {revision}");
                Reply::new("200 OK", revision.to_string())
            },
            Err(message) => Reply::new("405 Method Not Allowed", message),
        })
    })
    .with_report(|id, error| eprintln!("[signal {id}] {error}"));
    serve_signaling(listener, config, hooks).await?;
    Ok(())
}

#[cfg(feature = "distillery-chronicle-fixture")]
fn distillery_chronicle_observer() -> Result<ChronicleObserver, Box<dyn std::error::Error>> {
    #[derive(serde::Deserialize)]
    struct Fixture {
        jobs: Vec<mesh::Job>,
    }

    let fixture: Fixture =
        serde_json::from_str(include_str!("../../tests/fixtures/distillery_board.json"))?;
    let board = mesh::JobBoard::fold_from_snapshot(
        [0; 32],
        &mesh::JobBoardSnapshot {
            jobs: fixture.jobs,
            devices: None,
        },
        std::iter::empty(),
    );
    Ok(ChronicleObserver::new(
        &board,
        &[
            ResidentReceipt::MaintenanceIdle,
            ResidentReceipt::StopRequested,
        ],
        ChronicleRevision::new(41, 7, 11),
    ))
}

async fn admit_and_serve(
    id: u64,
    answerer: Answerer,
    hosted: Arc<Mutex<HostedInvite>>,
    host: Arc<Mutex<ResidentProjectionHost>>,
    provider: Arc<InMemoryProvider>,
) -> Result<(), String> {
    let carrier = answerer
        .accept()
        .await
        .map_err(|error| format!("the data channel never opened: {error}"))?;
    println!(
        "[session {id}] OPEN  label {:?}  udp {}",
        carrier.channel_label(),
        carrier.local_addr()
    );
    if let Some(prints) = carrier.fingerprints() {
        println!(
            "[session {id}] dtls client {}",
            prints.client().to_sdp_hex()
        );
        println!(
            "[session {id}] dtls server {}",
            prints.server().to_sdp_hex()
        );
    }

    let served = {
        let mut hosted = hosted.lock().await;
        admit_webrtc_catalog(
            &host,
            carrier,
            provider.as_ref(),
            &mut hosted,
            ROOT_AUTHORITY,
            DELEGATION_TTL_MS,
            now_ms,
        )
        .await
        .map_err(|error| format!("join or catalog route refused: {error}"))?
    };
    println!("[session {id}] admitted");
    let projection = served.projection();
    println!(
        "[session {id}] serving subject {} on {}",
        hex8(&projection.subject()),
        projection.session().0
    );

    let summary = served
        .finish()
        .await
        .map_err(|error| format!("the served WebRTC projection failed: {error}"))?;
    println!(
        "[session {id}] served {} request(s); ended {:?}",
        summary.answered, summary.end
    );

    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hex8(bytes: &[u8]) -> String {
    hex(&bytes[..4.min(bytes.len())])
}
