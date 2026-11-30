use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Once;

static INIT: Once = Once::new();

pub fn init_file() -> bool {
    INIT.call_once(|| {
        let exes = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("orbital-spike-trace.log")));
        if let Some(path) = exes {
            let _ = OpenOptions::new().create(true).append(true).open(&path);
        }
    });
    true
}

pub fn log(msg: impl AsRef<str>) {
    let _ = init_file();
    let exes = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("orbital-spike-trace.log")));
    if let Some(path) = exes {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "[{}] {}", ts, msg.as_ref());
        }
    }
}
