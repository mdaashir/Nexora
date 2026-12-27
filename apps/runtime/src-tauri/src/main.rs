#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "linux"))]
mod website;

#[cfg(any(windows, target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use nexora_domain::FixtureManifest;

    const MANIFEST: &str = include_str!("../fixture-manifest.json");
    let manifest = FixtureManifest::from_json(MANIFEST)?;
    let start = manifest.start_url().clone();

    website::harden(tauri::Builder::default())
        .setup(move |app| {
            let title = app.config().product_name.as_deref().unwrap_or("Nexora");
            website::open(app, title, start)?;
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn main() -> std::process::ExitCode {
    // Other targets can build and test the domain crate but cannot run this proof.
    std::process::ExitCode::FAILURE
}
