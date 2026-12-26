//! Configuration of the untrusted website window.
//!
//! The application and the real-WebView2 boundary test both include this file,
//! so the test exercises the settings that ship.

use nexora_domain::FixtureUrl;
use tauri::{
    Builder, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    webview::NewWindowResponse,
};

/// Label of the remote window. The application ships no capability for it.
pub const LABEL: &str = "website";

/// Settings that apply to the whole application.
pub fn harden<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    // There is no trusted UI in this build. Do not install Tauri's default invoke transport script.
    builder.invoke_system("")
}

/// Open the website with navigation held to its origin and popups refused.
pub fn open<R: Runtime, M: Manager<R>>(
    manager: &M,
    title: &str,
    start: FixtureUrl,
) -> tauri::Result<WebviewWindow<R>> {
    WebviewWindowBuilder::new(manager, LABEL, WebviewUrl::External(start.as_url().clone()))
        .title(title)
        .on_navigation(move |url| start.allows_navigation(url))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
}
