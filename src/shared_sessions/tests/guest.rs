use super::*;
use eidetic::pack::{PackHeader, Part, SignedPack, WASM_COMPONENT};
use identity::InMemoryProvider;
use mere_resident::authority_guest::{AuthorityReview, GuestStore, POWER};

const NAME: &str = "turnstone-browsing-authority";

fn component() -> Vec<u8> {
    let guest = Path::new(env!("CARGO_MANIFEST_DIR")).join("authority-guest");
    let mut cargo = Process::new("cargo");
    cargo
        .current_dir(&guest)
        .args(["build", "--release", "--target", "wasm32-wasip2"]);
    for (key, _) in std::env::vars() {
        let kept = ["CARGO_HOME", "CARGO_BUILD_JOBS"].contains(&key.as_str());
        if !kept
            && ["CARGO", "RUSTC", "RUSTUP", "RUSTFLAGS", "RUSTDOCFLAGS"]
                .iter()
                .any(|prefix| key.starts_with(prefix))
        {
            cargo.env_remove(key);
        }
    }
    // Both disposable machines use the checkout's configured build output.
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .map(|path| std::path::absolute(path).expect("resolve Cargo target"))
        .unwrap_or_else(|| guest.join("target"));
    cargo.env("CARGO_TARGET_DIR", &target);
    assert!(cargo.status().unwrap().success(), "the guest did not build");
    let built = "wasm32-wasip2/release/turnstone_authority_guest.wasm";
    std::fs::read(target.join(built)).unwrap()
}

pub fn install(shared_root: &Path, persona: PersonaId) {
    let component = component();
    let author = InMemoryProvider::from_seed([0x58; 32]);
    let mut header = PackHeader::participant(
        "https://example.test/packs/turnstone-browsing-authority",
        "1.0.0",
        "MPL-2.0",
        NAME,
    );
    header.scopes = vec![POWER.into()];
    header.parts = vec![Part::of(
        &format!("{NAME}.wasm"),
        WASM_COMPONENT,
        "application/wasm",
        &component,
    )];
    let pack = SignedPack::seal(&header, author.master_keypair()).unwrap();
    let hash = SignedPack::open(&pack).unwrap().address.to_hex();
    let review = AuthorityReview::prepare(&pack, &hash, &component).unwrap();
    assert_eq!(review.domain, DOMAIN);
    let store = GuestStore::at(shared_root, persona);
    review
        .approve(&store, AppId::new(CUSTODY_APP), false)
        .unwrap();
}

pub fn a_draft_is_refused(domain: &Attached, live: &Graph) {
    let edits = difference(&Graph::new(), live).edits;
    let refused = domain.begin(edits).err().unwrap();
    assert!(refused.contains("the resident refused"), "{refused}");
}
