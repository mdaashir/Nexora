#![cfg(windows)]

use nexora_domain::FixtureManifest;
use tauri::{
    Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

const LOCAL_ORIGIN: &str = "http://tauri.localhost/";
const TRUSTED_LABEL: &str = "trusted-controls";
const WEBSITE_LABEL: &str = "website";
// Tauri's built-in read-only app-name command avoids registering any test command.
const APP_NAME: &str = "plugin:app|name";

fn request(url: &str) -> InvokeRequest {
    InvokeRequest {
        cmd: APP_NAME.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap(),
        body: InvokeBody::default(),
        headers: Default::default(),
        // Supply the correct key so a denial exercises authorization, not missing transport.
        invoke_key: INVOKE_KEY.into(),
    }
}

fn assert_denied(webview: &WebviewWindow<MockRuntime>, url: &str) {
    let error = get_ipc_response(webview, request(url)).expect_err("native command was allowed");
    assert!(
        error
            .as_str()
            .is_some_and(|text| text.contains("not allowed")),
        "expected an ACL denial for {} at {url}, got {error}",
        webview.label()
    );
}

#[test]
fn local_capability_requires_both_trusted_origin_and_label() {
    // Add the positive-control capability only to this in-memory test app.
    let app = mock_builder().build(tauri::generate_context!()).unwrap();
    app.add_capability(include_str!("fixtures/trusted-ipc.json"))
        .unwrap();
    let trusted = WebviewWindowBuilder::new(&app, TRUSTED_LABEL, WebviewUrl::default())
        .build()
        .unwrap();
    let fixture = FixtureManifest::from_json(include_str!("../fixture-manifest.json")).unwrap();
    let start = fixture.start_url().as_url();
    let website =
        WebviewWindowBuilder::new(&app, WEBSITE_LABEL, WebviewUrl::External(start.clone()))
            .build()
            .unwrap();

    let name: String = get_ipc_response(&trusted, request(LOCAL_ORIGIN))
        .expect("positive control: the trusted local WebView should be allowed")
        .deserialize()
        .unwrap();
    assert_eq!(name, "Nexora Windows Proof");

    assert_denied(&trusted, start.as_str());
    assert_denied(&website, LOCAL_ORIGIN);
    assert_denied(&website, start.as_str());
    assert_denied(&website, start.join("frame").unwrap().as_str());
}

#[test]
fn shipped_context_does_not_allow_app_name() {
    let app = mock_builder().build(tauri::generate_context!()).unwrap();
    let fixture = FixtureManifest::from_json(include_str!("../fixture-manifest.json")).unwrap();
    let start = fixture.start_url().as_url();
    let website =
        WebviewWindowBuilder::new(&app, WEBSITE_LABEL, WebviewUrl::External(start.clone()))
            .build()
            .unwrap();

    assert_denied(&website, start.as_str());
    assert_denied(&website, LOCAL_ORIGIN);

    // A mistakenly shipped test capability would still deny the website label.
    let trusted_label = WebviewWindowBuilder::new(&app, TRUSTED_LABEL, WebviewUrl::default())
        .build()
        .unwrap();
    assert_denied(&trusted_label, LOCAL_ORIGIN);
}
