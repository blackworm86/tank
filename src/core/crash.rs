//! What stopped the game, kept in a file: when a part of it panics the console closes with the reason in it, so the
//! reason is written beside the saves too (`saves/crolli.txt`, the newest last), for whoever plays to send.

use std::{
    backtrace::Backtrace,
    fs::OpenOptions,
    io::Write as _,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

/// The report's file, once [`install`]ed.
static FILE: OnceLock<PathBuf> = OnceLock::new();

/// The report's file under the game's folder `root`.
pub fn report_path(root: &Path) -> PathBuf {
    root.join("saves").join("crolli.txt")
}

/// One report: when (Unix seconds), how the game was started, what was said and where in the code, and of the calls
/// that led there (`trace`) only the game's own.
pub fn report(at_s: u64, args: &[String], message: &str, place: &str, trace: &str) -> String {
    let calls: Vec<&str> = trace.lines().map(str::trim).filter(|l| l.contains("rustline::")).collect();
    format!(
        "=== crollo, secondo Unix {at_s}\navvio: {}\nmotivo: {message}\ndove: {place}\nchiamate:\n  {}\n\n",
        if args.is_empty() { "dal titolo".to_string() } else { args.join(" ") },
        if calls.is_empty() { "(nessuna del gioco)".to_string() } else { calls.join("\n  ") },
    )
}

/// Adds `text` to the file, making its folder; one that cannot be written is left out.
fn append(file: &Path, text: &str) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(text.as_bytes());
    }
}

/// Now, Unix seconds, and the words the game was started with.
fn when_and_how() -> (u64, Vec<String>) {
    (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()), std::env::args().skip(1).collect())
}

/// Something that is no panic but stops the game, or would have (the graphics card lost, presentation/recover.rs):
/// added as a [`report`]. Before [`install`] (the tests, the tools) nothing is written.
pub fn note(message: &str, place: &str) {
    if let Some(file) = FILE.get() {
        let (at_s, args) = when_and_how();
        append(file, &report(at_s, &args, message, place, ""));
    }
}

/// From here on a panic of any thread adds its [`report`] to the file, after the usual lines on the console. A report
/// that cannot be written is left out: nothing here may stop the game a second time.
pub fn install(root: &Path) {
    let file = FILE.get_or_init(|| report_path(root)).clone();
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let said = info.payload();
        let message = said.downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| said.downcast_ref::<String>().cloned()).unwrap_or_else(|| "senza motivo scritto".into());
        let place = info.location().map_or_else(|| "ignoto".into(), ToString::to_string);
        let (at_s, args) = when_and_how();
        let text = report(at_s, &args, &message, &place, &Backtrace::force_capture().to_string());
        append(&file, &text);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_says_what_where_and_only_the_games_own_calls() {
        let trace = "   0: std::panicking::begin_panic\n   1: rustline::systems::combat::fight\n             at x.rs\n   2: bevy_ecs::run\n";
        let r = report(7, &["--sandbox".into()], "index out of bounds", "src/systems/combat.rs:10:5", trace);
        assert!(r.contains("avvio: --sandbox") && r.contains("motivo: index out of bounds") && r.contains("dove: src/systems/combat.rs:10:5"));
        assert!(r.contains("rustline::systems::combat::fight") && !r.contains("bevy_ecs") && !r.contains("begin_panic"));
    }

    #[test]
    fn started_from_the_title_and_with_no_call_of_ours_it_still_reads() {
        let r = report(0, &[], "m", "p", "");
        assert!(r.contains("avvio: dal titolo") && r.contains("(nessuna del gioco)"));
    }
}
