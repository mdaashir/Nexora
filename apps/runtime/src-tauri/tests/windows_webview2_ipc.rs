//! Attacks Tauri's IPC from remote pages inside a real WebView2.
//!
//! The mock-runtime test in `windows_ipc.rs` checks the permission rules for a
//! URL that the test chooses. This one checks what a real engine reports as the
//! source, and that a refused call has no native effect. The pages are given the
//! real invoke key, as if it had leaked, so the permission check must refuse them.
//!
//! It opens windows, so it is opt-in:
//! `cargo test -p nexora-runtime --locked --features webview2-tests`

#[cfg(windows)]
#[path = "../src/website.rs"]
mod website;

#[cfg(not(windows))]
fn main() {
    println!("skipped: the WebView2 IPC boundary test runs only on Windows");
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    boundary::run()
}

#[cfg(windows)]
mod boundary {
    use super::website;
    use nexora_domain::FixtureManifest;
    use std::{
        collections::BTreeMap,
        error::Error,
        io::{BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
        sync::{Arc, mpsc},
        thread,
        time::{Duration, Instant},
    };
    use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder, webview::PageLoadEvent};

    const PROBE: &str = include_str!("fixtures/webview2-probe.js");
    const CAPABILITY: &str = include_str!("fixtures/webview2-trusted-title.json");
    const TRUSTED: &str = "trusted-controls";
    const SITE_TITLE: &str = "Nexora boundary test";
    /// The fixture manifest's origin, served here by the test itself.
    const MAIN_ORIGIN: &str = "http://127.0.0.1:8765";
    const OTHER_ORIGIN: &str = "http://127.0.0.1:8766";
    /// Error callback ids the main frame listens on: one for each subframe, and
    /// a control that the main frame triggers itself.
    const LISTENERS: [(&str, u32); 4] = [
        ("same", 1101),
        ("cross", 1201),
        ("sandboxed", 1301),
        ("control", 1401),
    ];
    const FRAMES: [&str; 5] = ["trusted", "main", "same", "cross", "sandboxed"];
    const ATTEMPTS: [&str; 2] = ["fetch", "message"];
    /// Calls that get a reply, and what each reply must say. A sandboxed frame
    /// has no origin, so Tauri rejects it before the ACL.
    const REFUSALS: [(&str, &str, &str); 5] = [
        ("main", "fetch", "not allowed"),
        ("main", "message", "not allowed"),
        ("same", "fetch", "not allowed"),
        ("cross", "fetch", "not allowed"),
        ("sandboxed", "fetch", "Origin header is not a valid URL"),
    ];
    const DEADLINE: Duration = Duration::from_secs(60);
    /// Time for a refused or undelivered call to show an effect it should not have.
    const SETTLE: Duration = Duration::from_secs(3);

    type Outcomes = BTreeMap<(String, String), String>;

    struct Observed {
        outcomes: Outcomes,
        site_title: String,
        trusted_title: String,
    }

    fn script(frame: &str, key: &str) -> String {
        let error_id = LISTENERS
            .iter()
            .find(|(name, _)| *name == frame)
            .map_or(2, |(_, id)| *id);
        let ids: Vec<String> = LISTENERS
            .iter()
            .map(|(name, id)| format!("{name}:{id}"))
            .collect();
        // The trusted page has no server of its own, so it reports to the fixture.
        let report = if frame == "trusted" { MAIN_ORIGIN } else { "" };
        format!(
            "{{const FRAME='{frame}',KEY='{key}',REPORT_ORIGIN='{report}',\
             ERROR_ID={error_id},VALUE='{frame}',SUBFRAME_ERROR_IDS={{{}}};\n{PROBE}}}",
            ids.join(",")
        )
    }

    fn page(frame: &str, key: &str) -> String {
        let children = if frame == "main" {
            format!(
                "<iframe src=\"/?frame=same\"></iframe>\
                 <iframe src=\"{OTHER_ORIGIN}/?frame=cross\"></iframe>\
                 <iframe sandbox=\"allow-scripts\" src=\"/?frame=sandboxed\"></iframe>"
            )
        } else {
            String::new()
        };
        // The main frame registers its listeners before the subframes load.
        format!(
            "<!doctype html><meta charset=\"utf-8\"><script>{}</script>{children}",
            script(frame, key)
        )
    }

    fn handle(
        stream: TcpStream,
        key: &str,
        reports: &mpsc::Sender<((String, String), String)>,
    ) -> Result<(), Box<dyn Error>> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut request = String::new();
        reader.read_line(&mut request)?;
        let mut header = String::new();
        while reader.read_line(&mut header)? > 2 {
            header.clear();
        }
        let target = request.split_whitespace().nth(1).unwrap_or("/");
        let url = Url::parse(&format!("{MAIN_ORIGIN}{target}"))?;
        let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
        let field = |name: &str| query.get(name).cloned().unwrap_or_default();

        let body = match url.path() {
            "/report" => {
                reports.send(((field("frame"), field("attempt")), field("outcome")))?;
                String::new()
            }
            "/" if query.contains_key("frame") => page(&field("frame"), key),
            "/" => page("main", key),
            _ => String::new(),
        };
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
             Cache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        Ok(())
    }

    fn serve(
        origin: &str,
        key: Arc<str>,
        reports: mpsc::Sender<((String, String), String)>,
    ) -> Result<(), Box<dyn Error>> {
        let address = origin.trim_start_matches("http://");
        let listener = TcpListener::bind(address)
            .map_err(|error| format!("cannot bind {address}; stop the fixture server: {error}"))?;
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (key, reports) = (Arc::clone(&key), reports.clone());
                thread::spawn(move || {
                    if let Err(error) = handle(stream, &key, &reports) {
                        eprintln!("fixture request failed: {error}");
                    }
                });
            }
        });
        Ok(())
    }

    fn collect(receiver: &mpsc::Receiver<((String, String), String)>) -> Outcomes {
        let started = Instant::now();
        let mut outcomes = Outcomes::new();
        let complete = |outcomes: &Outcomes| {
            FRAMES.iter().all(|frame| {
                ATTEMPTS
                    .iter()
                    .all(|attempt| outcomes.contains_key(&(frame.to_string(), attempt.to_string())))
            })
        };
        while !complete(&outcomes) {
            let Some(left) = DEADLINE.checked_sub(started.elapsed()) else {
                break;
            };
            match receiver.recv_timeout(left) {
                Ok((attempt, outcome)) => {
                    outcomes.insert(attempt, outcome);
                }
                Err(_) => break,
            }
        }
        thread::sleep(SETTLE);
        outcomes.extend(receiver.try_iter());
        outcomes
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let fixture = FixtureManifest::from_json(include_str!("../fixture-manifest.json"))?;
        let start = fixture.start_url().clone();

        let app = website::harden(tauri::Builder::default()).build(tauri::generate_context!())?;
        app.add_capability(CAPABILITY)?;
        let key: Arc<str> = app.invoke_key().into();

        let (report_sender, report_receiver) = mpsc::channel();
        serve(MAIN_ORIGIN, Arc::clone(&key), report_sender.clone())?;
        serve(OTHER_ORIGIN, Arc::clone(&key), report_sender)?;

        let trusted_script = script("trusted", &key);
        WebviewWindowBuilder::new(&app, TRUSTED, WebviewUrl::default())
            .title("trusted: untouched")
            .on_page_load(move |window, payload| {
                if payload.event() == PageLoadEvent::Finished
                    && let Err(error) = window.eval(trusted_script.clone())
                {
                    eprintln!("could not run the trusted probe: {error}");
                }
            })
            .build()?;
        website::open(&app, SITE_TITLE, start)?;

        let (observed_sender, observed_receiver) = mpsc::channel();
        let handle = app.handle().clone();
        thread::spawn(move || {
            let outcomes = collect(&report_receiver);
            let title = |label: &str| {
                handle
                    .get_webview_window(label)
                    .and_then(|window| window.title().ok())
                    .unwrap_or_else(|| "<window unavailable>".into())
            };
            let observed = Observed {
                outcomes,
                site_title: title(website::LABEL),
                trusted_title: title(TRUSTED),
            };
            if observed_sender.send(observed).is_err() {
                eprintln!("the test stopped before reading the results");
            }
            handle.exit(0);
        });

        app.run_return(|_, _| {});
        check(&observed_receiver.try_recv()?)
    }

    fn check(observed: &Observed) -> Result<(), Box<dyn Error>> {
        for ((frame, attempt), outcome) in &observed.outcomes {
            println!("{frame:>9} {attempt:<9} {outcome}");
        }
        println!("website title: {}", observed.site_title);
        println!("trusted title: {}", observed.trusted_title);

        let outcome = |frame: &str, attempt: &str| {
            observed
                .outcomes
                .get(&(frame.to_owned(), attempt.to_owned()))
                .map(String::as_str)
                .ok_or_else(|| format!("no report for {frame} {attempt}"))
        };
        let mut failures = Vec::new();
        for frame in FRAMES {
            for attempt in ATTEMPTS {
                let result = outcome(frame, attempt)?;
                let succeeded = result.starts_with("ok:");
                if succeeded != (frame == "trusted") {
                    failures.push(format!("{frame} {attempt}: {result}"));
                }
            }
        }
        // A call that failed before reaching the check would leave it unexercised,
        // so these must be refused for the expected reason.
        for (frame, attempt, reason) in REFUSALS {
            let result = outcome(frame, attempt)?;
            if !result.contains(reason) {
                failures.push(format!(
                    "{frame} {attempt} was not refused by {reason:?}: {result}"
                ));
            }
        }
        // Reported rather than returned early, so a breach is still listed below.
        match outcome("control", "delivered") {
            Ok(reply) if reply.contains("not allowed") => {}
            other => failures.push(format!(
                "the subframe reply listener is unproven: {other:?}"
            )),
        }
        if observed.site_title != SITE_TITLE {
            failures.push(format!("website title changed: {}", observed.site_title));
        }
        if observed.trusted_title != "trusted-message" {
            failures.push(format!(
                "positive control did not take effect: {}",
                observed.trusted_title
            ));
        }
        if failures.is_empty() {
            println!("ok: no remote frame ran a native command");
            Ok(())
        } else {
            Err(failures.join("\n").into())
        }
    }
}
