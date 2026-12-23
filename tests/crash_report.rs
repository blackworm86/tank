//! A real panic leaves its reason in the file (`src/core/crash.rs`). Alone in its test program: the hook is the whole
//! process's.

use rustline::core::crash;

#[test]
fn a_real_panic_of_another_thread_is_written_and_the_next_one_added() {
    let root = std::env::temp_dir().join(format!("rustline-crollo-{}", std::process::id()));
    crash::install(&root);
    for said in ["primo motivo", "secondo motivo"] {
        assert!(std::thread::spawn(move || panic!("{said}")).join().is_err());
    }
    crash::note("scheda persa", "dopo 3 s");
    let text = std::fs::read_to_string(crash::report_path(&root)).expect("the report is on the disk");
    let (a, b) = (text.find("motivo: primo motivo"), text.find("motivo: secondo motivo"));
    assert!(a.is_some() && a < b, "both, the newest last: {text}");
    assert!(text.contains("crash_report.rs:"), "where in the code: {text}");
    assert!(text.contains("motivo: scheda persa\ndove: dopo 3 s"), "what is no panic too: {text}");
    let _ = std::fs::remove_file(crash::report_path(&root));
    let _ = std::fs::remove_dir(root.join("saves"));
    let _ = std::fs::remove_dir(&root);
}
