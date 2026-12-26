use super::*;

pub(super) fn content_engines_with_client_limits(
    limits: crate::client_limits::BrowserClientLimits,
    stores: &fetch::Stores,
    #[cfg(feature = "scripted-webgl")] scripted: Option<&super::scripted_webgl::ScriptedWebGl>,
    #[cfg(feature = "scripted-webgl")] store: crate::page_storage::PageStore,
    #[cfg(feature = "scripted-webgl")] proxy: crate::shell::ShellEventProxy,
) -> SessionRegistry<Scene> {
    let remote = RemoteFetcher::new(limits.resources).with_smolweb_request_limits(
        limits.fetch.max_request_header_bytes,
        limits.fetch.max_response_header_line_bytes,
    );
    let mut engines = content_engines_with_remote(remote.clone().with_context(stores.context()));
    #[cfg(feature = "scripted-webgl")]
    if let Some(scripted) = scripted {
        let remote = remote.with_context(stores.without_cookies().context());
        scripted.register(&mut engines, remote, store, proxy);
    }
    engines
}
