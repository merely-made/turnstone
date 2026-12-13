// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller3;
use windows::core::Interface;

fn view_scale(producer: &PlatformWebSurfaceProducer) -> windows::core::Result<(f64, f64)> {
    let controller = producer.controller();
    let density = controller.cast::<ICoreWebView2Controller3>()?;
    let (mut raster, mut zoom) = (0., 0.);
    // SAFETY: both interfaces belong to the live producer on this UI thread.
    // Each out-parameter points to a local f64 for the entire call.
    unsafe {
        density.RasterizationScale(&mut raster)?;
        controller.ZoomFactor(&mut zoom)?;
    }
    Ok((raster, zoom))
}

fn physical_menu_point(x: f64, y: f64, raster: f64, zoom: f64) -> Option<(f64, f64)> {
    let scale = raster * zoom;
    if ![raster, zoom, scale]
        .iter()
        .all(|s| s.is_finite() && *s > 0.)
    {
        return None;
    }
    let point = (x * scale, y * scale);
    let limit = f64::from(f32::MAX);
    (point.0.abs() <= limit && point.1.abs() <= limit).then_some(point)
}

impl WebSurface for TurnstoneScryProducer {
    fn capabilities(&self) -> WebSurfaceCapabilities {
        host_capabilities(
            self.inner.capabilities(),
            self.find.available(),
            self.prompts.permissions_available(),
            self.prompts.authentication_available(),
        )
    }

    fn answer_permission(
        &mut self,
        id: inker::UserAgentRequestId,
        answer: inker::PermissionAnswer,
    ) -> Result<(), SurfaceError> {
        self.prompts.answer_permission(id, answer)
    }

    fn answer_http_authentication(
        &mut self,
        id: inker::UserAgentRequestId,
        answer: &inker::HttpAuthenticationAnswer,
    ) -> Result<(), SurfaceError> {
        self.prompts.answer_http_authentication(id, answer)
    }

    fn document_find(
        &mut self,
        query: &inker::DocumentFindQuery,
        direction: inker::DocumentFindDirection,
        find_next: bool,
    ) -> Result<(), SurfaceError> {
        self.find.request(query, direction, find_next)
    }

    fn clear_document_find(&mut self) -> Result<(), SurfaceError> {
        self.find.clear()
    }

    fn navigate_to_url(&mut self, url: &str) -> Result<(), SurfaceError> {
        self.inner.navigate_to_url(url)
    }

    fn navigate_to_string(&mut self, html: &str) -> Result<(), SurfaceError> {
        self.inner.navigate_to_string(html)
    }

    fn reload(&mut self) -> Result<(), SurfaceError> {
        self.inner.reload()
    }

    fn stop(&mut self) -> Result<(), SurfaceError> {
        self.inner.stop()
    }

    fn go_back(&mut self) -> Result<(), SurfaceError> {
        self.inner.go_back()
    }

    fn go_forward(&mut self) -> Result<(), SurfaceError> {
        self.inner.go_forward()
    }

    fn can_go_back(&self) -> bool {
        self.inner.can_go_back()
    }

    fn can_go_forward(&self) -> bool {
        self.inner.can_go_forward()
    }

    fn set_cookie(&mut self, cookie: &Cookie) -> Result<(), SurfaceError> {
        self.inner.set_cookie(cookie)
    }

    fn request_cookies_for_url(&mut self, id: WebRequestId, url: &str) -> Result<(), SurfaceError> {
        self.inner.request_cookies_for_url(id, url)
    }

    fn request_script_result(
        &mut self,
        id: WebRequestId,
        script: &str,
    ) -> Result<(), SurfaceError> {
        self.inner.request_script_result(id, script)
    }

    fn poll_web_event(&mut self) -> Option<WebSurfaceEvent> {
        // Drain native callbacks first so navigation can retire a late find
        // completion before it is attributed to the replacement document.
        if let Some(mut event) = self.inner.poll_web_event() {
            if let WebSurfaceEvent::ContextMenuRequested { x, y, .. } = &mut event {
                // Scry reports CSS pixels. The shell adds the physical tile
                // origin separately, so apply only the actual WebView scale.
                let point = view_scale(&self.producer.borrow())
                    .ok()
                    .and_then(|(raster, zoom)| physical_menu_point(*x, *y, raster, zoom));
                let Some(point) = point else {
                    return Some(WebSurfaceEvent::BackendDiagnostic {
                        severity: "warn".into(),
                        message: "WebView2 context menu coordinates or scale unavailable".into(),
                    });
                };
                (*x, *y) = point;
            }
            // Prompts retire in NavigationStarting itself. By the time this
            // queue drains the replacement page may already be awaiting one.
            if matches!(event, WebSurfaceEvent::ProcessCrashed { .. }) {
                self.prompts.withdraw();
            }
            if matches!(
                event,
                WebSurfaceEvent::Navigation(inker::NavigationEvent::Started { .. })
                    | WebSurfaceEvent::ProcessCrashed { .. }
            ) && let Err(error) = self.find.clear()
            {
                tracing::warn!(%error, "retiring WebView2 find session failed");
            }
            return Some(event);
        }
        self.prompts.poll().or_else(|| self.find.poll())
    }
}

#[test]
fn scry_context_menu_applies_native_density_and_effective_zoom_once() {
    assert_eq!(physical_menu_point(27., 10., 1.5, 1.), Some((40.5, 15.)));
    assert_eq!(physical_menu_point(8., 4., 1.5, 1.25), Some((15., 7.5)));
    assert_eq!(physical_menu_point(0., 0., 2., 0.5), Some((0., 0.)));
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(physical_menu_point(1., 2., bad, 1.).is_none());
        assert!(physical_menu_point(1., 2., 1., bad).is_none());
    }
    assert!(physical_menu_point(f64::NAN, 1., 1., 1.).is_none());
    assert!(physical_menu_point(1., f64::MAX, 2., 1.).is_none());
    assert!(physical_menu_point(0., 0., f64::MAX, 2.).is_none());
}
