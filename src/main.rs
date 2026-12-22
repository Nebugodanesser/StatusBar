//! StatusBar — a windowless system monitor for the Linux system tray.

mod control;
mod i18n;
mod metrics;
mod tray;
mod tray_icons;

use std::env;
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use control::Command;
use i18n::I18n;
use metrics::{CpuSampler, Snapshot};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let i18n = I18n::load();

    if args.len() > 1 {
        print_unknown(&i18n, &args[1]);
        return ExitCode::from(2);
    }

    if let Some(arg) = args.first() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help(&i18n);
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--quit" => {
                return match control::send_quit() {
                    Ok(true) => {
                        println!("{}", i18n.t("cli_quit_sent"));
                        ExitCode::SUCCESS
                    }
                    Ok(false) => {
                        println!("{}", i18n.t("cli_not_running"));
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!(
                            "statusbar: {}",
                            i18n.tf("cli_quit_error", &[("error", error.to_string())])
                        );
                        ExitCode::FAILURE
                    }
                };
            }
            other => {
                print_unknown(&i18n, other);
                return ExitCode::from(2);
            }
        }
    }

    run_daemon(&i18n)
}

fn print_unknown(i18n: &I18n, arg: &str) {
    eprintln!(
        "statusbar: {}",
        i18n.tf("cli_unknown_arg", &[("arg", arg.to_string())])
    );
    eprintln!("{}", i18n.t("cli_usage"));
}

fn print_help(i18n: &I18n) {
    println!("{} {}", i18n.t("app_name"), env!("CARGO_PKG_VERSION"));
    println!("{}", i18n.t("cli_about"));
    println!();
    println!("{}", i18n.t("cli_usage"));
    println!("{}", i18n.t("cli_help_help"));
    println!("{}", i18n.t("cli_help_version"));
    println!("{}", i18n.t("cli_help_quit"));
}

fn run_daemon(i18n: &I18n) -> ExitCode {
    let guard = match control::acquire() {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            eprintln!("{}", i18n.t("cli_already_running"));
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!(
                "statusbar: {}",
                i18n.tf("cli_runtime_failed", &[("error", error.to_string())])
            );
            return ExitCode::FAILURE;
        }
    };

    let (tx, rx) = mpsc::channel::<Command>();
    if let Err(error) = control::start_listener(&guard, tx.clone()) {
        eprintln!(
            "statusbar: {}",
            i18n.tf("cli_runtime_failed", &[("error", error.to_string())])
        );
        return ExitCode::FAILURE;
    }

    let mut sampler = CpuSampler::new();
    let mut snapshot = Snapshot::initial(&mut sampler);
    let mut handles: Vec<tray::TrayHandle> = Vec::new();
    tray::watch_watcher(tx.clone());

    loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Command::Quit) => break,
            Ok(Command::WatcherAvailable(true)) if handles.is_empty() => {
                match tray::spawn(snapshot.clone(), i18n.clone(), tx.clone()) {
                    Ok(spawned) => handles = spawned,
                    Err(error) => {
                        eprintln!(
                            "statusbar: {}",
                            i18n.tf("cli_tray_failed", &[("error", error.to_string())])
                        );
                        return ExitCode::FAILURE;
                    }
                }
            }
            Ok(Command::WatcherAvailable(false)) if !handles.is_empty() => {
                for handle in handles.drain(..) {
                    handle.shutdown().wait();
                }
            }
            Ok(Command::WatcherAvailable(_)) => {}
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                snapshot = Snapshot::refresh(&mut sampler);
                if !handles.is_empty() {
                    tray::update(&handles, snapshot.clone());
                }
            }
        }
    }

    for handle in &handles {
        handle.shutdown().wait();
    }
    drop(guard);
    ExitCode::SUCCESS
}
