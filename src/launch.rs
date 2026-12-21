use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use winit::event_loop::EventLoop;

use crate::application::{Application, DEFAULT_ENTRY, STOCK, Selection};
use crate::graph_coop::{guest, worker};

enum Launch {
    Address(Option<String>),
    Contact(PathBuf),
    Annotation(PathBuf, String),
    Invitation(guest::Visit),
}

impl Launch {
    fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Self, &'static str> {
        let Some(first) = arguments.next() else {
            return Ok(Self::Address(None));
        };
        match first.to_str() {
            Some("--open-annotation") => {
                let file = arguments.next().filter(|p| !p.is_empty());
                let note = arguments
                    .next()
                    .and_then(|arg| arg.into_string().ok())
                    .filter(|id| !id.is_empty());
                match (file, note, arguments.next()) {
                    (Some(path), Some(note), None) => Ok(Self::Annotation(path.into(), note)),
                    _ => Err("usage: turnstone --open-annotation FILE NOTE_IRI"),
                }
            },
            Some("--contact") => {
                let path = arguments.next().filter(|path| !path.is_empty());
                match (path, arguments.next()) {
                    (Some(path), None) => Ok(Self::Contact(path.into())),
                    _ => Err("usage: turnstone --contact FILE"),
                }
            },
            Some("--invitation") => {
                let invitation = arguments.next().filter(|path| !path.is_empty());
                let flag = arguments.next();
                let contact = arguments.next().filter(|path| !path.is_empty());
                match (invitation, flag.as_deref(), contact, arguments.next()) {
                    (Some(invitation), Some(flag), Some(contact), None)
                        if flag == OsStr::new("--contact") =>
                    {
                        Ok(Self::Invitation(guest::Visit {
                            invitation: invitation.into(),
                            contact: contact.into(),
                        }))
                    },
                    _ => Err("usage: turnstone --invitation FILE --contact FILE"),
                }
            },
            Some(address) => Ok(Self::Address(Some(address.into()))),
            None => Err("the address must be valid UTF-8"),
        }
    }
}

struct LaunchOptions {
    source: Option<PathBuf>,
    entry: String,
}

impl LaunchOptions {
    fn read(
        arguments: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
        inspect: bool,
    ) -> Result<Self, String> {
        let mut source = None;
        let mut entry = None;
        while let Some(flag) = arguments.peek() {
            if flag == "--application" {
                arguments.next();
                if source.is_some() {
                    return Err("choose one application definition".into());
                }
                source = Some(
                    arguments
                        .next()
                        .filter(|arg| !arg.is_empty())
                        .ok_or("--application needs a TOML file")?
                        .into(),
                );
            } else if flag == "--entry" {
                arguments.next();
                if entry.is_some() {
                    return Err("choose one application entry".into());
                }
                entry = Some(
                    arguments
                        .next()
                        .and_then(|arg| arg.into_string().ok())
                        .filter(|arg| !arg.is_empty())
                        .ok_or("--entry needs a name")?,
                );
            } else if inspect && source.is_none() {
                source = arguments.next().map(PathBuf::from);
            } else {
                break;
            }
        }
        Ok(Self {
            source,
            entry: entry.unwrap_or_else(|| DEFAULT_ENTRY.into()),
        })
    }

    fn selection(&self) -> Result<Selection, String> {
        let source = self
            .source
            .as_ref()
            .map(|path| {
                std::fs::read_to_string(path)
                    .map_err(|error| format!("{}: {error}", path.display()))
            })
            .transpose()?;
        Selection::host(source.as_deref().unwrap_or(STOCK)).map_err(|error| error.to_string())
    }
}

pub fn inspect_application(arguments: impl Iterator<Item = OsString>) -> i32 {
    let mut arguments = arguments.peekable();
    let result = LaunchOptions::read(&mut arguments, true).and_then(|selected| {
        if arguments.next().is_some() {
            return Err("usage: turnstone --inspect-application [FILE] [--entry NAME]".into());
        }
        let selection = selected.selection()?;
        print!("{}", selection.inspect(&selected.entry));
        Ok(selection.prepare(&selected.entry).is_ok())
    });
    match result {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(error) => {
            eprintln!("turnstone: {error}");
            2
        },
    }
}

fn launch_command_line() -> i32 {
    let mut arguments = std::env::args_os().skip(1).peekable();
    if arguments
        .peek()
        .is_some_and(|arg| arg == "--inspect-application")
    {
        arguments.next();
        return inspect_application(arguments);
    }
    let project = match LaunchOptions::read(&mut arguments, false).and_then(|selected| {
        selected
            .selection()?
            .prepare(&selected.entry)
            .map_err(|error| error.to_string())
    }) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("Turnstone could not open its application: {error}");
            return 1;
        },
    };
    match Launch::parse(arguments) {
        Ok(Launch::Address(address)) => start_app(project, address, None),
        Ok(Launch::Annotation(path, note)) => {
            let target = turnstone_ontology::selected_profile()
                .map_err(str::to_owned)
                .and_then(|profile| turnstone_ontology::open_annotation(profile, &path, &note));
            match target {
                Ok(address) => start_app(project, Some(address.into()), None),
                Err(error) => {
                    eprintln!("turnstone: {error}");
                    1
                },
            }
        },
        Ok(Launch::Invitation(visit)) => start_app(project, None, Some(visit)),
        Ok(Launch::Contact(path)) => match worker::export_contact(&path) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("turnstone: could not export public co-op contact: {error}");
                1
            },
        },
        Err(error) => {
            eprintln!("turnstone: {error}");
            2
        },
    }
}

fn start_app(project: Application, address: Option<String>, visit: Option<guest::Visit>) -> i32 {
    use tracing_subscriber::prelude::*;

    let address = match project.launch(address.as_deref().unwrap_or_default()) {
        Ok(crate::application::Destination::Address(url))
            if address
                .as_deref()
                .and_then(crate::shell::practice_audio::normalize_recording_path)
                .is_none() =>
        {
            Some(url)
        },
        Ok(crate::application::Destination::Resume) => None,
        Ok(_) => address,
        Err(error) => {
            eprintln!("Turnstone could not open its application: {error}");
            return 1;
        },
    };
    let diagnostic_run = apparatus_core::RunId::from(uuid::Uuid::new_v4().to_string());
    let reactive_boot = apparatus_core::SourceBootId::from(uuid::Uuid::new_v4().to_string());
    let (reactive_layer, reactive_receiver) =
        crate::reactive_trace::channel(diagnostic_run.clone(), reactive_boot.clone());
    let fmt_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("turnstone=info"));
    let reactive_filter = tracing_subscriber::filter::filter_fn(|metadata| {
        matches!(
            metadata.target(),
            "cambium::reactive" | "meristem::reactive"
        )
    });
    let reactive_layer = reactive_layer.with_filter(reactive_filter);
    let fmt_layer = tracing_subscriber::fmt::layer().with_filter(fmt_filter);
    tracing_subscriber::registry()
        .with(reactive_layer)
        .with(fmt_layer)
        .init();

    if let Err(error) = turnstone_ontology::selected_profile() {
        tracing::warn!(%error, "Turnstone ontology lens unavailable");
    }

    match (&address, visit.is_some()) {
        (Some(url), _) => tracing::info!(%url, "turnstone starting on an address"),
        (_, true) => tracing::info!("turnstone starting with a co-op invitation"),
        _ => tracing::info!("turnstone starting"),
    }

    #[cfg(all(feature = "weld", target_os = "macos"))]
    let pump_cef = crate::shell::weld::prepare_runtime();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    let proxy = event_loop.create_proxy();
    let mut shell = crate::shell::Shell::new_with_diagnostic_run(
        proxy,
        project,
        address,
        diagnostic_run,
        visit,
    );
    if shell
        .attach_reactive_trace(reactive_receiver, &reactive_boot)
        .is_err()
    {
        tracing::warn!("reactive diagnostics receiver did not attach to this run");
    }
    #[cfg(all(feature = "weld", target_os = "macos"))]
    let cef_timer = pump_cef.then(crate::shell::weld::start_runtime_pump);
    let result = event_loop.run_app(Box::new(shell));
    #[cfg(all(
        feature = "servo",
        any(windows, target_os = "macos", target_os = "linux")
    ))]
    if let Err(error) = crate::servo_host::shutdown() {
        tracing::warn!(%error, "could not shut down the Servo process root");
    }
    #[cfg(all(feature = "weld", target_os = "macos"))]
    if let Some(timer) = cef_timer {
        timer.invalidate();
        crate::shell::weld::shutdown_runtime();
    }
    result.expect("event loop error");
    0
}

pub fn run_command_line() -> i32 {
    run_direct_with(launch_command_line)
}

pub fn run_direct(address: Option<String>) -> i32 {
    run_direct_with(|| match Application::stock() {
        Ok(project) => start_app(project, address, None),
        Err(error) => {
            eprintln!("Turnstone could not open its application: {error}");
            1
        },
    })
}

fn run_direct_with(start: impl FnOnce() -> i32) -> i32 {
    #[cfg(all(feature = "weld", windows))]
    {
        crate::shell::weld::set_sandbox_route(crate::shell::weld::WeldSandboxRoute::Direct);
        if let Some(cef_path) = crate::shell::weld::runtime_path() {
            match welding::CefRuntime::execute_process_from(
                std::path::Path::new(&cef_path),
                welding::CefSandboxMode::UnsandboxedTrustedContent,
            ) {
                Ok(Some(code)) => return code,
                Ok(None) => {},
                Err(error) => {
                    eprintln!("turnstone: CEF subprocess probe failed: {error}");
                    return 1;
                },
            }
        }
    }
    start()
}

#[cfg(all(feature = "weld", windows))]
pub unsafe fn run_bootstrap(instance: *mut std::ffi::c_void, sandbox_info: *mut u8) -> i32 {
    let cef_path = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
        .or_else(|| {
            std::env::var_os("TURNSTONE_CEF_PATH")
                .or_else(|| std::env::var_os("CEF_PATH"))
                .map(std::path::PathBuf::from)
        });
    let Some(cef_path) = cef_path else {
        eprintln!("turnstone: cannot locate the bundled CEF distribution");
        return 110;
    };
    let context: welding::CefWindowsSandboxContext<'static> =
        match unsafe { welding::CefWindowsSandboxContext::from_raw(instance, sandbox_info) } {
            Ok(context) => context,
            Err(error) => {
                eprintln!("turnstone: invalid CEF bootstrap sandbox context: {error}");
                return 111;
            },
        };
    match context.execute_process(&cef_path) {
        Ok(Some(code)) => return code,
        Ok(None) => {},
        Err(error) => {
            eprintln!("turnstone: sandboxed CEF subprocess probe failed: {error}");
            return 112;
        },
    }
    crate::shell::weld::set_sandbox_route(crate::shell::weld::WeldSandboxRoute::Bootstrap(context));
    launch_command_line()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Launch, &'static str> {
        Launch::parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn selecting_a_definition_does_not_consume_the_launch_request() {
        let mut arguments = [
            "--application",
            "my fork.toml",
            "--entry",
            "read",
            "mer3ly.net",
        ]
        .into_iter()
        .map(OsString::from)
        .peekable();
        let selected = LaunchOptions::read(&mut arguments, false).unwrap();
        assert_eq!(selected.entry, "read");
        assert_eq!(selected.source.unwrap(), PathBuf::from("my fork.toml"));
        assert!(
            matches!(Launch::parse(arguments), Ok(Launch::Address(Some(url))) if url == "mer3ly.net")
        );
        let mut arguments = ["fork.toml", "--entry", "read"]
            .into_iter()
            .map(OsString::from)
            .peekable();
        let selected = LaunchOptions::read(&mut arguments, true).unwrap();
        assert_eq!(selected.entry, "read");
        assert_eq!(selected.source.unwrap(), PathBuf::from("fork.toml"));
        assert!(arguments.next().is_none());
    }

    #[test]
    fn ambiguous_or_missing_selection_arguments_are_rejected() {
        for args in [
            vec!["--application"],
            vec!["--entry"],
            vec!["--entry", "first", "--entry", "second"],
        ] {
            let mut arguments = args.into_iter().map(OsString::from).peekable();
            assert!(LaunchOptions::read(&mut arguments, false).is_err());
        }
    }

    #[test]
    fn co_op_launch_preserves_the_selected_files() {
        let Launch::Invitation(visit) = parse(&[
            "--invitation",
            "shared graph.json",
            "--contact",
            "my contact.json",
        ])
        .unwrap() else {
            panic!("expected an invitation launch");
        };
        assert_eq!(visit.invitation, PathBuf::from("shared graph.json"));
        assert_eq!(visit.contact, PathBuf::from("my contact.json"));

        let Launch::Contact(path) = parse(&["--contact", "public contact.json"]).unwrap() else {
            panic!("expected a contact export");
        };
        assert_eq!(path, PathBuf::from("public contact.json"));
    }

    #[test]
    fn ontology_file_open_requires_a_note_identity() {
        assert!(
            matches!(parse(&["--open-annotation", "notes.json", "urn:note"]),
            Ok(Launch::Annotation(path, note)) if path == PathBuf::from("notes.json") && note == "urn:note")
        );
        assert!(parse(&["--open-annotation", "notes.json"]).is_err());
    }

    #[test]
    fn malformed_co_op_arguments_fail_before_startup() {
        assert!(parse(&["--contact"]).is_err());
        assert!(parse(&["--contact", "contact.json", "extra"]).is_err());
        assert!(parse(&["--invitation", "invite.json"]).is_err());
        assert!(parse(&["--invitation", "invite.json", "--other", "contact.json"]).is_err());
        assert!(parse(&["--invitation", "", "--contact", "contact.json"]).is_err());
        assert!(matches!(
            parse(&["mere://resident/notes"]).unwrap(),
            Launch::Address(Some(address)) if address == "mere://resident/notes"
        ));
    }
}
