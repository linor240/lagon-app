//! The native C# helper (helper/LagonHelper.cs): music, volume, PC stats, screen time, pop-ups.
//! Started, fed commands on stdin and read line by line (JSON) exactly as the Electron version did.

use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    thread,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
pub struct Helper {
    stdin: Mutex<Option<ChildStdin>>,
    child: Mutex<Option<Child>>,
    generation: AtomicU64, // bumps on every start/stop, so an old reader knows it is stale
}

impl Helper {
    pub fn running(&self) -> bool {
        self.stdin.lock().unwrap().is_some()
    }

    pub fn send(&self, cmd: &str) {
        if let Some(stdin) = self.stdin.lock().unwrap().as_mut() {
            let _ = writeln!(stdin, "{cmd}");
            let _ = stdin.flush();
        }
    }

    /// Starts the helper; `on_line` gets each line, `on_exit` is called if it stops by itself.
    pub fn start(
        &self,
        on_line: impl Fn(&str) + Send + 'static,
        on_exit: impl Fn(u64) + Send + 'static,
    ) -> Result<u64, String> {
        let exe = ensure_exe()?;
        let mut child = Command::new(exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("helper start: {e}"))?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        *self.stdin.lock().unwrap() = child.stdin.take();
        *self.child.lock().unwrap() = Some(child);
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(l) => on_line(&l),
                    Err(_) => break,
                }
            }
            on_exit(generation);
        });
        Ok(generation)
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    /// Marks the helper as gone after it exited by itself.
    pub fn forget(&self) {
        *self.stdin.lock().unwrap() = None;
        *self.child.lock().unwrap() = None;
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        *self.stdin.lock().unwrap() = None; // closing stdin makes it exit on its own
        if let Some(mut c) = self.child.lock().unwrap().take() {
            // a moment to exit cleanly (it closes its FPS session), then forced
            for _ in 0..30 {
                if matches!(c.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Where the helper lives: next to the exe (installed copy), in helper/ next to it (project
/// root), or in the source tree.
fn helper_dir() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let candidates = [
        exe_dir.clone(),
        exe_dir.join("helper"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("helper"),
    ];
    candidates
        .into_iter()
        .find(|d| d.join("LagonHelper.exe").exists() || d.join("LagonHelper.cs").exists())
}

fn modified(p: &Path) -> Option<std::time::SystemTime> {
    p.metadata().ok()?.modified().ok()
}

/// The helper exe, rebuilt from LagonHelper.cs with the C# compiler built into Windows when the
/// source is newer (same as helper/build.js).
fn ensure_exe() -> Result<PathBuf, String> {
    let dir = helper_dir().ok_or("helper not found")?;
    let exe = dir.join("LagonHelper.exe");
    let src = dir.join("LagonHelper.cs");
    let fresh = exe.exists() && (!src.exists() || modified(&exe) >= modified(&src));
    if fresh {
        return Ok(exe);
    }
    let windir = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    let fw = windir.join("Microsoft.NET").join("Framework64").join("v4.0.30319");
    let winmd = windir.join("System32").join("WinMetadata");
    let mut args: Vec<String> = vec!["/nologo".into(), "/optimize+".into(), "/target:exe".into(), "/platform:x64".into()];
    for f in ["Media", "Foundation", "Storage", "UI", "ApplicationModel", "Networking", "Devices"] {
        args.push(format!("/r:{}", winmd.join(format!("Windows.{f}.winmd")).display()));
    }
    for f in ["System.Runtime.dll", "System.Management.dll", "System.Runtime.InteropServices.WindowsRuntime.dll", "System.Runtime.WindowsRuntime.dll"] {
        args.push(format!("/r:{}", fw.join(f).display()));
    }
    // voice command: System.Speech only lives in the GAC
    args.push(format!("/r:{}", windir.join(r"Microsoft.NET\assembly\GAC_MSIL\System.Speech\v4.0_4.0.0.0__31bf3856ad364e35\System.Speech.dll").display()));
    args.push(format!("/out:{}", exe.display()));
    args.push(src.display().to_string());
    let out = Command::new(fw.join("csc.exe"))
        .args(&args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("csc: {e}"))?;
    if out.status.success() {
        Ok(exe)
    } else {
        Err(format!("helper build failed: {}", String::from_utf8_lossy(&out.stdout)))
    }
}
