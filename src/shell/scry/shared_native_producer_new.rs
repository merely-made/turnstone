// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::ICoreWebView2, NavigationStartingEventHandler,
};

pub(super) struct InputNavigation {
    web: ICoreWebView2,
    token: i64,
}

impl InputNavigation {
    pub(super) fn listen(input: &SharedNativeProducer) -> Result<Self, SurfaceError> {
        // Polling NavigationStarted is too late: frame and event polls can
        // dispatch the next input command before reading the native FIFO.
        let web = input.0.borrow().webview().clone();
        let queue = Rc::downgrade(&input.1);
        let handler = NavigationStartingEventHandler::create(Box::new(move |_, _| {
            if let Some(queue) = queue.upgrade() {
                queue.borrow_mut().navigation_started();
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: WebView2 retains this handler on the owner thread, and the
        // token remains valid on this same interface through unregistration.
        unsafe { web.add_NavigationStarting(&handler, &mut token) }
            .map_err(|error| spawn_error("bind input to document navigation", error))?;
        Ok(Self { web, token })
    }
}

impl Drop for InputNavigation {
    fn drop(&mut self) {
        // SAFETY: registration and cleanup use the retained owner-thread view.
        // Even if it is already closed, the callback holds only a weak queue.
        unsafe {
            let _ = self.web.remove_NavigationStarting(self.token);
        }
    }
}

impl SharedNativeProducer {
    pub(super) fn new(producer: Rc<RefCell<PlatformWebSurfaceProducer>>) -> Self {
        Self(
            producer,
            Rc::new(RefCell::new(KeyboardDispatchQueue::default())),
        )
    }

    pub(super) fn drive_keyboard(&self) -> Result<(), native::WebSurfaceError> {
        let Some(command) = self.1.borrow_mut().next(Instant::now())? else {
            return Ok(());
        };
        let weak_queue = Rc::downgrade(&self.1);
        let document = self.1.borrow().document.clone();
        let callback_document = document.clone();
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
            move |result: windows::core::Result<()>, json_result: String| {
                if let Some(queue) = weak_queue.upgrade() {
                    queue.borrow_mut().complete_in_document(
                        &callback_document,
                        keyboard_completion(
                            result.map_err(|error| error.to_string()),
                            &json_result,
                        ),
                    );
                }
                Ok(())
            },
        ));
        let method = CoTaskMemPWSTR::from(command.method());
        let params = CoTaskMemPWSTR::from(command.params());
        // SAFETY: the producer and callback stay on their construction thread;
        // WebView2 retains the callback for this asynchronous operation. The
        // callback holds only Weak queue state and cannot retain a closed page.
        let result = unsafe {
            tracing::debug!(target: "turnstone::scry_input", "begin keyboard CDP submission");
            self.0.borrow().webview().CallDevToolsProtocolMethod(
                *method.as_ref().as_pcwstr(),
                *params.as_ref().as_pcwstr(),
                &handler,
            )
        };
        tracing::debug!(target: "turnstone::scry_input", ok = result.is_ok(), "finished keyboard CDP submission");
        if let Err(error) = result {
            self.1.borrow_mut().complete_in_document(
                &document,
                Err(format!("Scry keyboard CDP dispatch failed: {error}")),
            );
        }
        self.1.borrow().check_failure()
    }
}
