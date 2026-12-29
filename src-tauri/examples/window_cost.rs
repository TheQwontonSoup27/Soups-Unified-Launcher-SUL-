//! What does SUL's window cost, and how much comes back when it is closed while SUL itself stays?
//!
//! `cargo run --profile try -p sul-tauri --example window_cost --features tauri/custom-protocol` opens SUL's real pages without
//! SUL's data: it lists no games and changes no settings. It then lets the page rest, closes the window with its page engine,
//! and opens them again, twice. Each step is one line; `.github/scripts/window-cost.ps1` measures the memory after each line.

use std::io::Write;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};

#[path = "../src/rest.rs"]
mod rest;

/// How long each step lasts: long enough for the memory to settle and be measured.
const STEP: Duration = Duration::from_secs(14);

fn main() {
    let start = Instant::now();
    let (loaded, loads) = channel();
    let app = tauri::Builder::default()
        .manage(rest::Rest::default())
        .on_window_event(|window, event| {
            if let WindowEvent::Resized(_) = event {
                rest::follow(window);
            }
        })
        .on_page_load(move |_, load| {
            if load.event() == PageLoadEvent::Finished {
                let _ = loaded.send(Instant::now());
            }
        })
        .build(tauri::generate_context!())
        .expect("the window library starts");
    say("ready", start.elapsed());

    let handle = app.handle().clone();
    thread::spawn(move || {
        if let Err(error) = steps(&handle, start, &loads) {
            println!("step failed {error}");
        }
        handle.exit(0);
    });
    app.run(|_, event| {
        // The last window closing would end the program. Here only the measuring thread ends it.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}

fn steps(app: &AppHandle, start: Instant, loads: &Receiver<Instant>) -> Result<(), String> {
    let wait = |from: Instant| {
        loads
            .recv_timeout(Duration::from_secs(60))
            .map(|at| at - from)
            .map_err(|_| "the page did not load in 60 seconds".to_owned())
    };
    say("open", wait(start)?);
    thread::sleep(STEP);

    let window = app.get_webview_window("main").ok_or("no window")?;
    window.minimize().map_err(|e| e.to_string())?;
    say("resting", Duration::ZERO);
    thread::sleep(STEP);
    drop(window);

    for _ in 0..2 {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let closing = Instant::now();
        window.destroy().map_err(|e| e.to_string())?;
        drop(window);
        while app.get_webview_window("main").is_some() {
            thread::sleep(Duration::from_millis(5));
        }
        say("asleep", closing.elapsed());
        thread::sleep(STEP);

        let waking = Instant::now();
        let config = app
            .config()
            .app
            .windows
            .first()
            .ok_or("no window in the settings")?;
        WebviewWindowBuilder::from_config(app, config)
            .and_then(|b| b.build())
            .map_err(|e| e.to_string())?;
        say("window", waking.elapsed());
        say("awake", wait(waking)?);
        thread::sleep(STEP);
    }
    Ok(())
}

fn say(step: &str, took: Duration) {
    println!("step {step} {} ms", took.as_millis());
    let _ = std::io::stdout().flush();
}
