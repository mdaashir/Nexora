#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use nexora_domain::FixtureManifest;
    use tauri::{WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

    const MANIFEST: &str = include_str!("../fixture-manifest.json");
    let manifest = FixtureManifest::from_json(MANIFEST)?;
    let start = manifest.start_url().clone();

    tauri::Builder::default()
        // There is no trusted UI in this build. Do not install Tauri's default invoke transport script.
        .invoke_system("")
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "website", WebviewUrl::External(start.as_url().clone()))
                .title("Nexora Windows Proof")
                .on_navigation(move |url| start.allows_navigation(url))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    // Other targets can build and test the domain crate but cannot run this proof.
    std::process::ExitCode::FAILURE
}
