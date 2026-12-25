use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::async_runtime::JoinHandle;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, Command};
use tokio::time::timeout;

use crate::logging::info;

const CLOSE_LIMIT: Duration = Duration::from_secs(3);
const LAST_WORDS_LIMIT: Duration = Duration::from_millis(500);
const TAIL_LINES: usize = 40;
const NOISE: [&str; 2] = ["*** dropping frame", "Last message repeated"];

pub struct Ffmpeg {
    pub child: Child,
    stdin: Option<ChildStdin>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub frames: u64,
    read: Option<u64>,
}

impl Progress {
    pub fn read(&mut self, line: &str) -> Option<bool> {
        let (key, value) = line.split_once('=')?;
        match key {
            "frame" => self.read = value.trim().parse().ok(),
            "progress" => {
                let frames = self.read.take().unwrap_or(0);
                let has_moved = frames > self.frames;
                self.frames = self.frames.max(frames);
                return Some(has_moved);
            }
            _ => {}
        }
        None
    }
}

pub fn path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let beside = exe.with_file_name(if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    });
    if beside.exists() {
        return Ok(beside);
    }
    #[cfg(debug_assertions)]
    {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries");
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let mut paths = files.map(|file| file.path());
        let is_ffmpeg = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("ffmpeg") && name.ends_with(".exe")
        };
        if let Some(found) = paths.find(is_ffmpeg) {
            return Ok(found);
        }
    }
    Err("ffmpeg not found; run src-tauri/scripts/get-ffmpeg.ps1".into())
}

fn spawn(program: &Path, args: &[String]) -> Result<Child, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let child = command.spawn().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    assign_to_job(&child);
    Ok(child)
}

impl Ffmpeg {
    pub fn start(program: &Path, args: &[String]) -> Result<Self, String> {
        let mut child = spawn(program, args)?;
        let stdin = child.stdin.take();
        Ok(Self { child, stdin })
    }

    pub async fn stop(mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"q\n").await;
        }
        if timeout(CLOSE_LIMIT, self.child.wait()).await.is_err() {
            let _ = self.child.kill().await;
        }
    }

    pub async fn kill(mut self) {
        let _ = timeout(LAST_WORDS_LIMIT, self.child.wait()).await;
        let _ = self.child.kill().await;
    }
}

pub async fn run_ffmpeg(program: &Path, args: &[String]) -> Result<Output, String> {
    run_with_input(program, args, &[]).await
}

pub async fn run_with_input(
    program: &Path,
    args: &[String],
    input: &[u8],
) -> Result<Output, String> {
    let mut child = spawn(program, args)?;
    let stdin = child.stdin.take();
    let feeding = async move {
        if let Some(mut stdin) = stdin {
            let _ = stdin.write_all(input).await;
        }
    };
    let ((), output) = tokio::join!(feeding, child.wait_with_output());
    output.map_err(|e| e.to_string())
}

pub struct Tail {
    lines: Arc<Mutex<VecDeque<String>>>,
    reading: Option<JoinHandle<()>>,
}

impl Tail {
    pub fn of(stderr: Option<ChildStderr>) -> Self {
        let lines = Arc::new(Mutex::new(VecDeque::new()));
        let kept = Arc::clone(&lines);
        let reading = stderr.map(|stderr| {
            tauri::async_runtime::spawn(async move {
                let mut read = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = read.next_line().await {
                    if NOISE.iter().any(|noise| line.contains(noise)) {
                        continue;
                    }
                    info!("[ffmpeg] {line}");
                    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                    kept.push_back(line);
                    if kept.len() > TAIL_LINES {
                        kept.pop_front();
                    }
                }
            })
        });
        Self { lines, reading }
    }

    pub async fn finish(self) -> Vec<String> {
        if let Some(reading) = self.reading {
            let _ = timeout(LAST_WORDS_LIMIT, reading).await;
        }
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.drain(..).collect()
    }
}

#[cfg(windows)]
fn assign_to_job(child: &Child) {
    use std::sync::OnceLock;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    static JOB: OnceLock<isize> = OnceLock::new();
    let handle = *JOB.get_or_init(|| unsafe {
        let Ok(h) = CreateJobObjectW(None, windows::core::PCWSTR::null()) else {
            return 0;
        };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        h.0 as isize
    });

    if handle == 0 {
        return;
    }
    if let Some(raw) = child.raw_handle() {
        unsafe {
            let _ = AssignProcessToJobObject(HANDLE(handle as *mut _), HANDLE(raw as *mut _));
        }
    }
}
