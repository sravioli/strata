//! The sandbox of tech design 0007: one run of `strata-extract` in nsjail, in its own child
//! cgroup of a delegated cgroup (`STRATA_CGROUP`), with the limits of 0007.
//!
//! The control group limits work with no root only in a delegated cgroup that holds no process
//! (#49, task 1.2). nsjail exits with 255 when it cannot start the sandbox, and with 128 + the
//! signal when the process stops on a signal.

use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

pub const NSJAIL: &str = "STRATA_NSJAIL";
pub const EXTRACT: &str = "STRATA_EXTRACT";
pub const CGROUP: &str = "STRATA_CGROUP";
/// The folder of the file of each run of `accurate` (0161). Only the worker can read it.
pub const INPUT_DIR: &str = "STRATA_INPUT_DIR";
/// The `mutool` of `accurate`: the pinned build (tech design 193). The sandbox mounts it at `/usr/bin/mutool`.
pub const MUTOOL_PATH: &str = "STRATA_MUTOOL";
/// The folder of `libpdfium.so` of `fast`.
pub const PDFIUM: &str = "STRATA_PDFIUM";
/// The folder of the JRE of `robust`.
pub const JRE: &str = "STRATA_JRE";
/// The folder of the PDFBox jar and of the class of Strata of `robust`.
pub const PDFBOX: &str = "STRATA_PDFBOX";

/// The processes of a run of `robust`: the JVM starts its own threads (0161).
pub const ROBUST_PROCESSES: u32 = 16;
/// The one variable of a run of `robust`. With no `/proc`, the JVM does not find its libraries.
pub const ROBUST_ENV: &str = "LD_LIBRARY_PATH=/jre/lib:/jre/lib/server";

// The paths in the sandbox are values of `strata-extract`, which runs the parsers.
use strata_extract::{MUTOOL, Magic, PdfParser};

/// The calls that fail with `EPERM` (owner, 2026-11-22). The list allows each other call: #103
/// owns the allowlist of 0007. seccomp does not see the operations of an io_uring ring, so the
/// ring calls are on the list (TC-49-10). kafel names `umount2` of x86_64 `umount`.
pub const SECCOMP: &str = "ERRNO(1) { io_uring_setup, io_uring_enter, io_uring_register, \
     ptrace, bpf, mount, umount, pivot_root, unshare, setns, keyctl, add_key, request_key, \
     perf_event_open, userfaultfd, process_vm_readv, process_vm_writev, init_module, \
     finit_module, delete_module, kexec_load, kexec_file_load, \
     socket(domain, type, protocol) { domain != 1 } } DEFAULT ALLOW";

/// The limits of one extraction. `LIMITS` holds the values of 0007. The L1 tests use shorter
/// time limits, so that a test does not wait 120 seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub memory: u64,
    pub cpu: Duration,
    pub wall: Duration,
    pub output: u64,
    pub processes: u32,
}

pub const LIMITS: Limits = Limits {
    memory: 1024 * 1024 * 1024,
    cpu: Duration::from_secs(60),
    wall: Duration::from_secs(120),
    output: strata_extract::MAX_OUTPUT,
    processes: 2,
};

/// How a run ended, in the order of the checks of the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// `oom_kill` above 0 in the cgroup of the run, whatever the exit code.
    Memory,
    /// The worker stopped the run at the output limit.
    OutputTooLarge,
    /// The worker stopped the run at the wall-clock limit, or nsjail or `RLIMIT_CPU` did (exit 137).
    Timeout,
    /// The caller stopped the run: the lease of the job is lost. Nothing writes the output.
    Cancelled,
    /// nsjail could not start the sandbox (exit 255). The cause is not in the file.
    SandboxFailure,
    /// The process stopped on a signal other than `SIGKILL`.
    Crash,
    /// The exit code of `strata-extract`, below 128.
    Exit(i32),
}

pub struct Run {
    pub stop: Stop,
    /// At most the output limit and one byte of standard output.
    pub output: Vec<u8>,
}

/// The sandbox of one worker process.
pub struct Sandbox {
    nsjail: PathBuf,
    extract: PathBuf,
    cgroup: PathBuf,
    limits: Limits,
    /// The folders of the enabled parsers. A parser that is not enabled has none.
    input_dir: Option<PathBuf>,
    mutool: Option<PathBuf>,
    pdfium: Option<PathBuf>,
    jre: Option<PathBuf>,
    pdfbox: Option<PathBuf>,
}

impl Sandbox {
    /// The sandbox from the variables, with the limits of 0007, for the `enabled` parsers.
    pub fn from_env(enabled: &[PdfParser]) -> Result<Self, String> {
        Self::from_vars(|k| std::env::var(k).ok(), LIMITS, enabled)
    }

    /// The sandbox from the values that `var` gives. Each error names its variable. The cgroup
    /// gets the controllers `memory`, `pids` and `cpu` for its children: the write fails when the
    /// cgroup is not delegated to the user, or holds a process. Only the folders of the `enabled`
    /// parsers are read.
    pub fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        limits: Limits,
        enabled: &[PdfParser],
    ) -> Result<Self, String> {
        let path = |name: &str| -> Result<PathBuf, String> {
            let value = var(name)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("set {name}"))?;
            let p = PathBuf::from(value);
            if p.exists() {
                Ok(p)
            } else {
                Err(format!("{name}: {} does not exist", p.display()))
            }
        };
        let (nsjail, extract, cgroup) = (path(NSJAIL)?, path(EXTRACT)?, path(CGROUP)?);
        let folder = |p: PdfParser, name: &str| match enabled.contains(&p) {
            true => path(name).map(Some),
            false => Ok(None),
        };
        let input_dir = folder(PdfParser::Accurate, INPUT_DIR)?;
        if let Some(dir) = &input_dir {
            private_dir(dir).map_err(|e| format!("{INPUT_DIR}: {}: {e}", dir.display()))?;
        }
        let mutool = folder(PdfParser::Accurate, MUTOOL_PATH)?;
        let pdfium = folder(PdfParser::Fast, PDFIUM)?;
        let (jre, pdfbox) = (
            folder(PdfParser::Robust, JRE)?,
            folder(PdfParser::Robust, PDFBOX)?,
        );
        // `write` with no `create`: a folder that is not a cgroup gets no new file.
        std::fs::OpenOptions::new()
            .write(true)
            .open(cgroup.join("cgroup.subtree_control"))
            .and_then(|mut f| std::io::Write::write_all(&mut f, b"+memory +pids +cpu"))
            .map_err(|e| {
                format!(
                    "{CGROUP}: {} is not an empty delegated cgroup: {e}",
                    cgroup.display()
                )
            })?;
        Ok(Sandbox {
            nsjail,
            extract,
            cgroup,
            limits,
            input_dir,
            mutool,
            pdfium,
            jre,
            pdfbox,
        })
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// The arguments of nsjail for one run of `parser` in `cgroup`, the cgroup of the run. `pdf`
    /// is true when the first bytes are a PDF: only then does the run get the parser of `parser`
    /// (design 0102). `csv` is the CSV hint. `input` is the file of a run of `accurate`. `None`
    /// when the parser of a PDF has no folder.
    fn args(
        &self,
        cgroup: &Path,
        parser: PdfParser,
        pdf: bool,
        csv: bool,
        input: Option<&Path>,
    ) -> Option<Vec<OsString>> {
        let l = &self.limits;
        let robust = pdf && parser == PdfParser::Robust;
        let processes = if robust {
            ROBUST_PROCESSES
        } else {
            l.processes
        };
        let mib = |b: u64| (b / (1024 * 1024)).max(1).to_string();
        let mut a: Vec<OsString> = Vec::new();
        let mut push = |s: &str| a.push(s.into());
        for s in ["-Mo", "-Q", "--use_cgroupv2", "--disable_proc"] {
            push(s);
        }
        let values = [
            ("--cgroup_mem_max", l.memory.to_string()),
            ("--cgroup_mem_swap_max", "0".into()),
            ("--cgroup_pids_max", processes.to_string()),
            ("--cgroup_cpu_ms_per_sec", "1000".into()),
            // Above the cgroup limit, so that the cgroup stops the process and the class is
            // `ExtractionMemory`, not a failed allocation.
            ("--rlimit_as", mib(l.memory.saturating_mul(4))),
            ("--rlimit_cpu", l.cpu.as_secs().max(1).to_string()),
            ("--rlimit_fsize", "0".into()),
            ("--rlimit_nofile", "32".into()),
            ("--rlimit_core", "0".into()),
            // nsjail stops the process also when the worker stopped (TC-7-10).
            ("--time_limit", (l.wall.as_secs() + 1).to_string()),
            ("--seccomp_string", SECCOMP.into()),
        ];
        for (k, v) in values {
            push(k);
            push(&v);
        }
        a.push("--cgroupv2_mount".into());
        a.push(cgroup.into());
        // A read-only root with only the binaries and their libraries: no file of the worker.
        for dir in ["/lib", "/lib64", "/usr/lib", "/usr/lib64"] {
            let p = Path::new(dir);
            match std::fs::read_link(p) {
                Ok(target) => {
                    a.push("--symlink".into());
                    a.push(format!("{}:{dir}", target.display()).into());
                }
                Err(_) if p.is_dir() => {
                    a.push("--bindmount_ro".into());
                    a.push(dir.into());
                }
                // Not a link and not a folder: this system has no such folder, so the root of
                // the sandbox does not get it.
                Err(_) => {}
            }
        }
        if Path::new("/etc/ld.so.cache").exists() {
            a.push("--bindmount_ro".into());
            a.push("/etc/ld.so.cache".into());
        }
        // Only the parser of the run, read-only. `mutool` needs no data folder (task 1.4).
        let mount = |from: &Path, to: &str| -> OsString {
            let mut m = OsString::from(from.as_os_str());
            m.push(":");
            m.push(to);
            m
        };
        let mounts = match parser {
            _ if !pdf => vec![],
            PdfParser::Accurate => vec![
                mount(self.mutool.as_deref()?, MUTOOL),
                mount(input?, "/in.pdf"),
            ],
            PdfParser::Fast => vec![mount(self.pdfium.as_deref()?, "/pdfium")],
            PdfParser::Robust => vec![
                mount(self.jre.as_deref()?, "/jre"),
                mount(self.pdfbox.as_deref()?, "/pdfbox"),
            ],
        };
        for m in mounts {
            a.push("--bindmount_ro".into());
            a.push(m);
        }
        if robust {
            a.push("-E".into());
            a.push(ROBUST_ENV.into());
        }
        a.extend([
            "--bindmount_ro".into(),
            mount(&self.extract, "/strata-extract"),
            "--".into(),
            "/strata-extract".into(),
            parser.as_str().into(),
        ]);
        if csv {
            a.push("csv".into());
        }
        Some(a)
    }

    /// Runs `strata-extract` for `parser` with `input` on its standard input, and the CSV hint
    /// when `csv` is true. The run stops at the limits, or when `cancel` ends. A run of a PDF with
    /// `accurate` gets the same bytes in a new file of `STRATA_INPUT_DIR`, which goes after the
    /// run for each result.
    pub async fn run(
        &self,
        input: &[u8],
        parser: PdfParser,
        csv: bool,
        cancel: impl Future<Output = ()>,
    ) -> Run {
        let pdf = Magic::of(input) == Magic::Pdf;
        static N: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "run-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        );
        let failure = |what: &str, e: &dyn std::fmt::Display| {
            tracing::error!(error = %e, "{what}");
            Run {
                stop: Stop::SandboxFailure,
                output: Vec::new(),
            }
        };
        let file = match (parser, &self.input_dir) {
            (PdfParser::Accurate, Some(dir)) if pdf => {
                match InputFile::write(dir.join(&name), input) {
                    Ok(f) => Some(f),
                    Err(e) => return failure("the input file of a run", &e),
                }
            }
            _ => None,
        };
        let cgroup = self.cgroup.join(&name);
        if let Err(e) = std::fs::create_dir(&cgroup) {
            return failure("the cgroup of a run", &e);
        }
        let input_file = file.as_ref().map(|f| f.0.as_path());
        let result = match self.args(&cgroup, parser, pdf, csv, input_file) {
            Some(args) => self.run_in(&cgroup, args, input, cancel).await,
            None => failure("a parser with no folder", &parser.as_str()),
        };
        remove_cgroup(&cgroup).await;
        drop(file);
        result
    }

    async fn run_in(
        &self,
        cgroup: &Path,
        args: Vec<OsString>,
        input: &[u8],
        cancel: impl Future<Output = ()>,
    ) -> Run {
        let child = Command::new(&self.nsjail)
            .args(args)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // nsjail and the process share this descriptor, so it can hold tenant content.
            .stderr(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(error = %e, "nsjail does not start");
                return Run {
                    stop: Stop::SandboxFailure,
                    output: Vec::new(),
                };
            }
        };
        let (mut stdin, mut stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let limit = usize::try_from(self.limits.output)
            .unwrap_or(usize::MAX)
            .saturating_add(1);
        let mut output = Vec::new();
        let mut too_large = false;
        // A process can write without a read of its input: the write and the read go together.
        let write = async {
            // A process that stops early closes the pipe: that is not the result.
            let _ = stdin.write_all(input).await;
            drop(stdin);
        };
        let read = async {
            let mut buf = vec![0; 64 * 1024];
            loop {
                match stdout.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        output.extend_from_slice(&buf[..n.min(limit - output.len())]);
                        if output.len() >= limit {
                            too_large = true;
                            kill(cgroup);
                            break;
                        }
                    }
                }
            }
        };
        let mut io = Box::pin(async { tokio::join!(write, read) });
        let deadline = tokio::time::Instant::now() + self.limits.wall;
        tokio::pin!(cancel);
        let mut stopped = None;
        let mut status = None;
        tokio::select! {
            _ = &mut io => {}
            () = tokio::time::sleep_until(deadline) => stopped = Some(Stop::Timeout),
            () = &mut cancel => stopped = Some(Stop::Cancelled),
        }
        drop(io);
        if stopped.is_none() {
            // The process can close its output and go on: the wait has the same limits.
            tokio::select! {
                s = child.wait() => status = Some(s),
                () = tokio::time::sleep_until(deadline) => stopped = Some(Stop::Timeout),
                () = &mut cancel => stopped = Some(Stop::Cancelled),
            }
        }
        let status = match status {
            Some(s) => s,
            None => {
                kill(cgroup);
                // nsjail ends when its process ends. A stop of nsjail itself would leave its cgroup.
                match tokio::time::timeout(Duration::from_secs(10), child.wait()).await {
                    Ok(s) => s,
                    Err(_) => {
                        let _ = child.start_kill();
                        child.wait().await
                    }
                }
            }
        };
        let oom = oom_kills(cgroup).await > 0;
        let stop = match (oom, too_large, stopped, status.map(|s| s.code())) {
            (true, ..) => Stop::Memory,
            (_, true, ..) => Stop::OutputTooLarge,
            (_, _, Some(s), _) => s,
            (.., Ok(Some(255))) | (.., Err(_)) => Stop::SandboxFailure,
            (.., Ok(Some(137))) => Stop::Timeout,
            (.., Ok(Some(c))) if c >= 128 => Stop::Crash,
            (.., Ok(Some(c))) => Stop::Exit(c),
            // nsjail itself stopped on a signal.
            (.., Ok(None)) => Stop::SandboxFailure,
        };
        Run { stop, output }
    }
}

/// The file of a run of `accurate`. It goes when the value goes, for each result of the run.
struct InputFile(PathBuf);

impl InputFile {
    /// A new file with `bytes`, that only the user of the worker can read.
    fn write(path: PathBuf, bytes: &[u8]) -> std::io::Result<Self> {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        // The value exists before the write, so a failed write also removes the file.
        let file = InputFile(path);
        std::io::Write::write_all(&mut f, bytes)?;
        Ok(file)
    }
}

impl Drop for InputFile {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_file(&self.0) {
            tracing::error!(error = %e, "the removal of the input file of a run");
        }
    }
}

/// The rule of `STRATA_INPUT_DIR`: a folder of the user of the worker, with no right for the
/// group or for other users. The worker does not create it.
fn private_dir(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    // The owner of `/proc/self` is the user of this process.
    let me = std::fs::metadata("/proc/self")
        .map_err(|e| e.to_string())?
        .uid();
    if !m.is_dir() {
        Err("is not a folder".into())
    } else if m.uid() != me {
        Err("belongs to a different user".into())
    } else if m.mode() & 0o077 != 0 {
        Err("gives a right to the group or to other users (use mode 0700)".into())
    } else {
        Ok(())
    }
}

/// Stops each process in the cgroup of the run (cgroup v2, `cgroup.kill`).
fn kill(cgroup: &Path) {
    if let Err(e) = std::fs::write(cgroup.join("cgroup.kill"), "1") {
        tracing::error!(error = %e, "cgroup.kill");
    }
}

/// The count of processes that the kernel stopped for memory in the cgroup of the run and its
/// children. The count stays after nsjail removes its child cgroup.
async fn oom_kills(cgroup: &Path) -> u64 {
    // The kernel can count the stop a short time after the process ends.
    for _ in 0..50 {
        let events = std::fs::read_to_string(cgroup.join("cgroup.events")).unwrap_or_default();
        if events.lines().any(|l| l == "populated 0") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    std::fs::read_to_string(cgroup.join("memory.events"))
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("oom_kill ")?.parse().ok())
        .unwrap_or(0)
}

/// Removes the cgroup of the run and the child cgroups that nsjail left.
async fn remove_cgroup(cgroup: &Path) {
    for _ in 0..50 {
        if let Ok(entries) = std::fs::read_dir(cgroup) {
            for e in entries.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    let _ = std::fs::remove_dir(e.path());
                }
            }
        }
        if std::fs::remove_dir(cgroup).is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tracing::error!(cgroup = %cgroup.display(), "the cgroup of a run stays");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&'static str, String)]) -> impl Fn(&str) -> Option<String> {
        let pairs = pairs.to_vec();
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone())
    }

    #[test]
    fn each_missing_setting_is_named() {
        let here = std::env::current_dir().unwrap().display().to_string();
        let all = [
            (NSJAIL, here.clone()),
            (EXTRACT, here.clone()),
            (CGROUP, "/nonexistent/cgroup".into()),
        ];
        for name in [NSJAIL, EXTRACT, CGROUP] {
            let some: Vec<_> = all.iter().filter(|(n, _)| *n != name).cloned().collect();
            let e = Sandbox::from_vars(vars(&some), LIMITS, &[]).err().unwrap();
            assert!(e.contains(name), "{e}");
        }
        let e = Sandbox::from_vars(vars(&all), LIMITS, &[]).err().unwrap();
        assert!(e.starts_with(CGROUP) && e.contains("does not exist"), "{e}");
        let not_cgroup = [
            (NSJAIL, here.clone()),
            (EXTRACT, here.clone()),
            (CGROUP, here),
        ];
        let e = Sandbox::from_vars(vars(&not_cgroup), LIMITS, &[])
            .err()
            .unwrap();
        assert!(e.contains("not an empty delegated cgroup"), "{e}");
    }

    /// A new folder with `mode`, for the rule of `STRATA_INPUT_DIR`.
    fn folder(mode: u32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "strata-input-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        dir
    }

    /// Scenarios "A folder of a parser that is missing", "An input folder that other users can
    /// read" and "No folder of a parser that is not enabled", before the write of the cgroup.
    #[test]
    fn the_folders_of_the_enabled_parsers() {
        let here = std::env::current_dir().unwrap().display().to_string();
        let ok_dir = folder(0o700);
        let ok = ok_dir.display().to_string();
        let base = vec![
            (NSJAIL, here.clone()),
            (EXTRACT, here.clone()),
            (CGROUP, here.clone()),
        ];
        let all = [
            (INPUT_DIR, ok.clone()),
            (MUTOOL_PATH, here.clone()),
            (PDFIUM, here.clone()),
            (JRE, here.clone()),
            (PDFBOX, here.clone()),
        ];
        for name in [INPUT_DIR, MUTOOL_PATH, PDFIUM, JRE, PDFBOX] {
            for value in [None, Some("/nonexistent/folder".to_string())] {
                let mut v = base.clone();
                v.extend(all.iter().filter(|(n, _)| *n != name).cloned());
                v.extend(value.map(|x| (name, x)));
                let e = Sandbox::from_vars(vars(&v), LIMITS, &PdfParser::ALL)
                    .err()
                    .unwrap();
                assert!(e.contains(name), "{name}: {e}");
            }
        }
        for mode in [0o750, 0o705, 0o777] {
            let dir = folder(mode);
            let mut v = base.clone();
            v.push((INPUT_DIR, dir.display().to_string()));
            let e = Sandbox::from_vars(vars(&v), LIMITS, &[PdfParser::Accurate])
                .err()
                .unwrap();
            std::fs::remove_dir(dir).unwrap();
            assert!(
                e.starts_with(INPUT_DIR) && e.contains("0700"),
                "{mode:o}: {e}"
            );
        }
        // Only accurate: no other folder is read, so the error is the cgroup.
        let mut v = base.clone();
        v.push((INPUT_DIR, ok));
        v.push((MUTOOL_PATH, here.clone()));
        let e = Sandbox::from_vars(vars(&v), LIMITS, &[PdfParser::Accurate])
            .err()
            .unwrap();
        assert!(e.contains("not an empty delegated cgroup"), "{e}");
        std::fs::remove_dir(ok_dir).unwrap();
    }

    fn test_sandbox() -> Sandbox {
        Sandbox {
            nsjail: "/n".into(),
            extract: "/x/strata-extract".into(),
            cgroup: "/c".into(),
            limits: LIMITS,
            input_dir: Some("/i".into()),
            mutool: Some("/m".into()),
            pdfium: Some("/p".into()),
            jre: Some("/j".into()),
            pdfbox: Some("/b".into()),
        }
    }

    fn args(s: &Sandbox, parser: PdfParser) -> String {
        args_of(s, parser, true, false)
    }

    fn args_of(s: &Sandbox, parser: PdfParser, pdf: bool, csv: bool) -> String {
        s.args(
            Path::new("/c/run"),
            parser,
            pdf,
            csv,
            Some(Path::new("/i/run-1")),
        )
        .unwrap()
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
    }

    /// The mounts, the process limit and the environment of each parser (task 6.3).
    #[test]
    fn each_parser_gets_only_its_mounts() {
        let s = test_sandbox();
        let accurate = args(&s, PdfParser::Accurate);
        let fast = args(&s, PdfParser::Fast);
        let robust = args(&s, PdfParser::Robust);
        for (a, parts) in [
            (
                &accurate,
                &[
                    "--cgroup_pids_max 2",
                    "--bindmount_ro /m:/usr/bin/mutool",
                    "--bindmount_ro /i/run-1:/in.pdf",
                    "-- /strata-extract accurate",
                ][..],
            ),
            (
                &fast,
                &[
                    "--cgroup_pids_max 2",
                    "--bindmount_ro /p:/pdfium",
                    "-- /strata-extract fast",
                ][..],
            ),
            (
                &robust,
                &[
                    "--cgroup_pids_max 16",
                    "--bindmount_ro /j:/jre",
                    "--bindmount_ro /b:/pdfbox",
                    "-E LD_LIBRARY_PATH=/jre/lib:/jre/lib/server",
                    "-- /strata-extract robust",
                ][..],
            ),
        ] {
            for part in parts {
                assert!(a.contains(part), "{part}: {a}");
            }
        }
        assert!(!accurate.contains(" -E ") && !fast.contains(" -E "));
        assert_eq!(robust.matches(" -E ").count(), 1);
        assert!(!fast.contains("mutool") && !fast.contains("/jre"));
        assert!(!robust.contains("mutool") && !robust.contains("/pdfium"));
        assert!(!accurate.contains("/pdfium") && !accurate.contains("/jre"));
        // A parser with no folder gets no arguments.
        let none = Sandbox {
            pdfium: None,
            mutool: None,
            ..test_sandbox()
        };
        assert!(
            none.args(Path::new("/c/run"), PdfParser::Fast, true, false, None)
                .is_none()
        );
        assert!(
            none.args(Path::new("/c/run"), PdfParser::Accurate, true, false, None)
                .is_none()
        );
    }

    /// A file that is not PDF gets no parser, and the CSV hint is the last argument (design 0102).
    #[test]
    fn no_pdf_parser_for_a_file_that_is_not_pdf() {
        let s = test_sandbox();
        for parser in PdfParser::ALL {
            let a = args_of(&s, parser, false, false);
            assert!(a.contains("--cgroup_pids_max 2"), "{a}");
            assert!(!a.contains(" -E "), "{a}");
            for m in ["mutool", "/in.pdf", "/pdfium", "/jre", "/pdfbox"] {
                assert!(!a.contains(m), "{m}: {a}");
            }
            assert!(
                a.ends_with(&format!("-- /strata-extract {}", parser.as_str())),
                "{a}"
            );
        }
        let none = Sandbox {
            pdfium: None,
            jre: None,
            pdfbox: None,
            ..test_sandbox()
        };
        assert!(
            none.args(Path::new("/c/run"), PdfParser::Robust, false, true, None)
                .is_some()
        );
        assert!(
            args_of(&s, PdfParser::Accurate, true, true)
                .ends_with("-- /strata-extract accurate csv")
        );
        assert!(
            args_of(&s, PdfParser::Robust, false, true).ends_with("-- /strata-extract robust csv")
        );
    }

    #[test]
    fn the_arguments_hold_the_limits_and_no_root_of_the_worker() {
        let s = test_sandbox();
        let a: Vec<String> = s
            .args(Path::new("/c/run"), PdfParser::Fast, true, false, None)
            .unwrap()
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        let joined = a.join(" ");
        for part in [
            "--cgroup_mem_max 1073741824",
            "--cgroup_pids_max 2",
            "--rlimit_cpu 60",
            "--rlimit_fsize 0",
            "--time_limit 121",
            "--cgroupv2_mount /c/run",
            "--bindmount_ro /x/strata-extract:/strata-extract -- /strata-extract fast",
        ] {
            assert!(joined.contains(part), "{part}: {joined}");
        }
        assert!(SECCOMP.contains("io_uring_setup, io_uring_enter, io_uring_register"));
        assert!(
            !a.iter()
                .any(|x| x == "--chroot" || x == "--keep_env" || x == "-e")
        );
    }
}
