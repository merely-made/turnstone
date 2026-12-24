use super::*;

pub fn stage_install(path: &Path) -> Result<PendingInstall, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("unreadable pack: {err}"))?;
    let is_component = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wasm"));
    let label = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("participant")
        .to_string();
    let release = command_packs::Release::read(&command_packs::release_beside(path), &bytes);
    let mut pending = stage_body(path, label, bytes, is_component)?;
    match release {
        Ok(release) => pending.release = release,
        Err(why) => pending.signature_problem = Some(why),
    }
    Ok(pending)
}

pub(super) fn stage_body(
    path: &Path,
    label: String,
    bytes: Vec<u8>,
    is_component: bool,
) -> Result<PendingInstall, String> {
    if bytes.is_empty() {
        return Err("the pack is empty".to_string());
    }
    let subject = Subject::new(*BodyRevision::of(&bytes).0.as_bytes());
    let body = if is_component {
        PackBody::Component(bytes)
    } else {
        let source = String::from_utf8(bytes).map_err(|_| {
            "the pack is not valid UTF-8 (a component must end in .wasm)".to_string()
        })?;
        if source.trim().is_empty() {
            return Err("the pack is empty".to_string());
        }
        PackBody::Scenario(source)
    };
    let (watch_url, deadband) = match &body {
        PackBody::Scenario(source) => (parse_watch(source), parse_deadband(source)?),
        PackBody::Component(_) => (None, None),
    };
    Ok(PendingInstall {
        path: path.to_path_buf(),
        label,
        body,
        subject,
        rings: default_rings(),
        watch_url,
        deadband,
        release: None,
        signature_problem: None,
        update_of: None,
    })
}
