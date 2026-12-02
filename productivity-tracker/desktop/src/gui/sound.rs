//! The ticking sound while a timer runs (the web app's kitchen-timer recording) and the chime when
//! a countdown ends. Played through the system's own command-line player, so no audio library is
//! needed: afplay on macOS, ffplay or mpg123 on Linux. Where none is found the app stays silent.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const TICK: &[u8] = include_bytes!("../../../sounds/kitchen-timer.mp3");

#[derive(Default)]
pub struct Sound {
    child: Option<Child>,
    file: Option<PathBuf>,
    /// No player could be started; stop trying.
    unavailable: bool,
}

fn quiet(cmd: &mut Command) -> &mut Command {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

fn players(file: &str) -> Vec<Vec<String>> {
    let f = file.to_string();
    if cfg!(target_os = "macos") {
        vec![vec!["afplay".into(), f]]
    } else if cfg!(target_os = "linux") {
        vec![
            vec!["ffplay".into(), "-nodisp".into(), "-autoexit".into(), "-loglevel".into(), "quiet".into(), f.clone()],
            vec!["mpg123".into(), "-q".into(), f],
        ]
    } else {
        vec![]
    }
}

impl Sound {
    fn tick_file(&mut self) -> Option<PathBuf> {
        if self.file.is_none() {
            let p = std::env::temp_dir().join("productivity-tracker-tick.mp3");
            if std::fs::write(&p, TICK).is_ok() {
                self.file = Some(p);
            }
        }
        self.file.clone()
    }

    /// Start or stop the loop. Called every tick; restarts the player when one pass of the recording ends.
    pub fn sync_tick(&mut self, want: bool) {
        if !want {
            if let Some(mut c) = self.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            return;
        }
        if self.unavailable {
            return;
        }
        let running = match &mut self.child {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        };
        if running {
            return;
        }
        let Some(file) = self.tick_file() else {
            self.unavailable = true;
            return;
        };
        let f = file.to_string_lossy().to_string();
        self.child = players(&f).into_iter().find_map(|argv| quiet(Command::new(&argv[0]).args(&argv[1..])).spawn().ok());
        if self.child.is_none() {
            self.unavailable = true;
        }
    }
}

/// A short sound when a countdown reaches zero.
pub fn chime() {
    let tries: Vec<Vec<&str>> = if cfg!(target_os = "macos") {
        vec![vec!["afplay", "/System/Library/Sounds/Glass.aiff"]]
    } else if cfg!(target_os = "linux") {
        vec![vec!["canberra-gtk-play", "-i", "complete"], vec!["paplay", "/usr/share/sounds/freedesktop/stereo/complete.oga"]]
    } else if cfg!(target_os = "windows") {
        vec![vec!["powershell", "-NoProfile", "-Command", "[console]::beep(880,180);[console]::beep(1320,350)"]]
    } else {
        vec![]
    };
    for argv in tries {
        if let Ok(mut c) = quiet(Command::new(argv[0]).args(&argv[1..])).spawn() {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
            return;
        }
    }
    print!("\x07");
}
