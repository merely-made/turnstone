// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(super) fn host_capabilities(
    mut caps: WebSurfaceCapabilities,
    find_available: bool,
    permissions_available: bool,
    authentication_available: bool,
) -> WebSurfaceCapabilities {
    caps.pointer.mouse = projected_event_capability(
        caps.pointer.mouse,
        "mouse buttons and Shift/Control are forwarded; WebView2 MouseVirtualKeys has no Alt/Meta state",
    );
    caps.document.find_in_page = if find_available {
        WebFeatureStatus::Partial {
            detail: "WebView2 text search, previous/next and count; no match rectangles".into(),
        }
    } else {
        WebFeatureStatus::unsupported("this WebView2 runtime does not provide Find")
    };
    caps.document.page_zoom = WebFeatureStatus::Partial {
        detail: "WebView2 controller zoom and immediate readback on the 25% to 500% ladder".into(),
    };
    caps.document.page_capture = WebFeatureStatus::unsupported(
        "Scry's Inker adapter does not implement correlated page capture",
    );
    caps.pdf = WebFeatureStatus::unsupported(
        "Scry's Inker adapter does not expose PDF export commands or completions",
    );
    caps.devtools = projected_event_capability(
        caps.devtools,
        "legacy settings toggle DevTools availability; opening DevTools is not forwarded",
    );
    caps.downloads = projected_event_capability(
        caps.downloads,
        "the host chooses a folder and reports transfer outcomes; pause and resume are unavailable",
    );
    caps.popups = projected_event_capability(
        caps.popups,
        "new-window requests are projected; popup-widget surfaces are not",
    );
    caps.permissions = if permissions_available {
        WebFeatureStatus::Partial {
            detail: "WebView2 deferred decisions for named permissions when profile saving can be disabled".into(),
        }
    } else {
        WebFeatureStatus::unsupported("deferred WebView2 permission decisions unavailable")
    };
    caps.auth = if authentication_available {
        WebFeatureStatus::Partial {
            detail: "deferred WebView2 challenge; server or proxy not distinguished, one-use answers only".into(),
        }
    } else {
        WebFeatureStatus::unsupported("deferred WebView2 authentication unavailable")
    };
    caps.context_menus = projected_event_capability(
        caps.context_menus,
        "context-menu position and link/image targets are projected; menu items and decisions are not",
    );
    caps.ime_observability = WebFeatureStatus::unsupported(
        "Scry's Inker adapter does not project composition or caret geometry",
    );
    caps.accessibility = WebFeatureStatus::unsupported(
        "Scry's Inker adapter does not project an accessibility tree",
    );
    caps.pointer.pen = projected_event_capability(
        caps.pointer.pen,
        "winit 0.30 does not identify pen versus touch in Turnstone's native input path",
    );
    caps.degradation_reasons.push(
        "Turnstone uses captured textures on an owned offscreen HWND; keyboard, preedit and commits use CDP; candidate geometry and native rehosting remain unavailable".into(),
    );
    caps
}
