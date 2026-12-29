use super::*;
use inker::{DocumentA11yActionRequest, SessionInput, SessionScrollKey};
use pelt_core::PeltHostEffect;

impl DocumentHost for Browser {
    fn poll(&mut self) -> bool {
        while self.pending() {
            match self.worker.results.try_recv() {
                Ok((id, report)) if id == self.navigation.request => {
                    self.receive(report);
                    return true;
                },
                Ok(_) => continue,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.fail("Gemini worker stopped".into());
                    return true;
                },
            }
        }
        false
    }

    fn pending(&self) -> bool {
        matches!(self.decision(), Decision::Loading)
    }

    fn ready(&self) -> bool {
        matches!(self.decision(), Decision::Opened { .. })
    }

    fn controller(&self) -> Option<&PeltController<Scene>> {
        self.content.as_ref()?.document()
    }

    fn status(&self) -> &str {
        &self.status
    }

    fn frame(&mut self, width: u32, height: u32) -> Scene {
        self.viewport = (width, height);
        if let Some(controller) = self.controller_mut() {
            match controller.try_frame(width, height) {
                Ok(scene) => return scene,
                Err(message) => self.fail(message),
            }
        }
        Scene::new(width, height)
    }

    fn presented(&mut self) {
        if let Some(controller) = self.controller_mut() {
            controller.mark_document_presented();
        }
    }

    fn input(&mut self, input: SessionInput) -> PeltHostEffect {
        let Some(content) = self.content.as_mut() else {
            return PeltHostEffect::default();
        };
        let effect = content.input(input, 1.0);
        self.drain_commands();
        effect
    }

    fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        self.controller_mut().is_some_and(|c| c.scroll_by(dx, dy))
    }

    fn scroll_for_key(&mut self, key: SessionScrollKey) -> bool {
        self.controller_mut().is_some_and(|c| c.scroll_for_key(key))
    }

    fn accessibility_action(&mut self, request: &DocumentA11yActionRequest) -> bool {
        self.controller_mut()
            .is_some_and(|c| c.dispatch_accessibility_action(request))
    }

    fn navigation(&mut self, command: Nav) {
        if command == Nav::Stop {
            if self.pending() || self.trust_pending() {
                self.stop();
                self.navigation.decision = Decision::Stopped;
                self.status = "Stopped".into();
            }
        } else if let Some(content) = self.content.as_mut() {
            content.command(command);
            self.drain_commands();
        } else {
            let address = match command {
                Nav::Address(url) => url,
                Nav::Reload => self.navigation.address.clone(),
                _ => return,
            };
            self.begin(pelt_core::next_fetch_request_id(), address);
        }
    }

    fn trust_pending(&self) -> bool {
        matches!(self.decision(), Decision::Transport(Failure::Changed(_)))
    }

    fn decide_trust(&mut self, accept: bool) {
        let Decision::Transport(Failure::Changed(change)) = self.decision() else {
            return;
        };
        if accept {
            self.fetch(Some(change.clone()));
        } else {
            self.stop();
            self.status = "Certificate change rejected".into();
            self.navigation.decision = Decision::RejectedCertificate;
        }
    }

    fn markdown_enabled(&self) -> Option<bool> {
        cfg!(feature = "markdown").then(|| self.markdown.load(Ordering::Acquire))
    }

    fn toggle_markdown(&mut self) {
        let Some(enabled) = self.markdown_enabled() else {
            return;
        };
        self.markdown.store(!enabled, Ordering::Release);
        if !enabled && let Some(page) = self.refused.take() {
            self.show(page);
        }
    }
}

/// Run the reference port with Gemini as its only transport.
///
/// # Errors
/// Returns invalid arguments, window creation or presentation failures.
pub fn run() -> Result<(), String> {
    let mut address = None;
    let mut pins = None;
    let mut frames = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--frames" => {
                frames = Some(
                    args.next()
                        .ok_or("Missing frame count")?
                        .parse::<u32>()
                        .map_err(|e| e.to_string())?,
                );
            },
            "--pins" => pins = Some(PathBuf::from(args.next().ok_or("Missing pin file")?)),
            "--help" | "-h" => {
                println!("pelt [--pins FILE] [--frames N] gemini://HOST/PATH");
                return Ok(());
            },
            _ if !arg.starts_with('-') && address.is_none() => address = Some(arg),
            _ => return Err(format!("Unexpected argument {arg}")),
        }
    }
    let address = address.ok_or("Supply a gemini:// address")?;
    let pins = pins
        .or_else(|| {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|dir| PathBuf::from(dir).join(".local/share"))
                })
                .map(|base| base.join("pelt/gemini-pins"))
        })
        .ok_or("Use --pins to specify the certificate store")?;
    pelt_desktop::run_document_viewer(Browser::new(address, pins), None, frames)?;
    Ok(())
}
