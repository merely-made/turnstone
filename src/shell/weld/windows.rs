use super::*;
use welding::CefWindowsSandboxContext;

pub(crate) enum WeldSandboxRoute {
    Direct,
    Bootstrap(CefWindowsSandboxContext<'static>),
}

thread_local! {
    static SANDBOX_ROUTE: std::cell::RefCell<Option<WeldSandboxRoute>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn runtime_path() -> Option<PathBuf> {
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .filter(|path| path.join("libcef.dll").is_file());
    if SANDBOX_ROUTE.with(|s| matches!(*s.borrow(), Some(WeldSandboxRoute::Bootstrap(_)))) {
        return bundled;
    }
    std::env::var_os("TURNSTONE_CEF_PATH")
        .or_else(|| std::env::var_os("CEF_PATH"))
        .map(PathBuf::from)
        .or(bundled)
}

pub(crate) fn set_sandbox_route(route: WeldSandboxRoute) {
    SANDBOX_ROUTE.with(|cell| *cell.borrow_mut() = Some(route));
}

pub(in crate::shell) fn initialize_runtime(
    cef_path: PathBuf,
    cache_root: &Path,
) -> Result<Arc<CefRuntime>, String> {
    std::fs::create_dir_all(cache_root).map_err(|error| {
        format!(
            "could not create Weld cache root {}: {error}",
            cache_root.display()
        )
    })?;
    let mut config = CefRuntimeConfig::new(cef_path, CefSandboxMode::UnsandboxedTrustedContent);
    config.cache_path = Some(cache_root.to_path_buf());
    config.user_agent = std::env::var("TURNSTONE_WELD_USER_AGENT")
        .ok()
        .filter(|value| !value.is_empty());
    config.user_agent_product = std::env::var("TURNSTONE_WELD_USER_AGENT_PRODUCT")
        .ok()
        .filter(|value| !value.is_empty());
    if config.user_agent.is_some() && config.user_agent_product.is_some() {
        return Err(
            "set only TURNSTONE_WELD_USER_AGENT or TURNSTONE_WELD_USER_AGENT_PRODUCT, not both"
                .into(),
        );
    }

    let preference = requested_sandbox_preference()?;
    SANDBOX_ROUTE.with(move |cell| {
        let route = cell.borrow();
        match (
            route.as_ref().unwrap_or(&WeldSandboxRoute::Direct),
            preference,
        ) {
            (WeldSandboxRoute::Direct, Some(SandboxPreference::Sandboxed)) => Err(
                "TURNSTONE_WELD_SANDBOX=sandboxed requires launching through the CEF Windows \
                 bootstrap route (RunWinMain); the direct turnstone.exe entry point cannot \
                 create a sandbox context"
                    .to_string(),
            ),
            (WeldSandboxRoute::Direct, _) => {
                config.sandbox = CefSandboxMode::UnsandboxedTrustedContent;
                CefRuntime::initialize(config)
                    .map(Arc::new)
                    .map_err(|error| format!("could not initialize Weld CEF runtime: {error}"))
            },
            (WeldSandboxRoute::Bootstrap(_), Some(SandboxPreference::Unsandboxed)) => Err(
                "TURNSTONE_WELD_SANDBOX=unsandboxed is not supported when launched through the \
                 CEF Windows bootstrap route; that context always initializes \
                 CefSandboxMode::Sandboxed"
                    .to_string(),
            ),
            (WeldSandboxRoute::Bootstrap(context), _) => {
                config.sandbox = CefSandboxMode::Sandboxed;
                context
                    .initialize(config)
                    .map(Arc::new)
                    .map_err(|error| format!("could not initialize Weld CEF runtime: {error}"))
            },
        }
    })
}
