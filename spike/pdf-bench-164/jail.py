"""One run of one engine on one PDF, in nsjail, as `crates/strata/src/sandbox.rs` does it.

Same flags, seccomp policy, limits, read-only root, empty environment, output cap and classification
of the stop. A run gets its own child cgroup of STRATA_CGROUP (scripts/in-cgroup.sh), and the
harness reads memory.peak, cpu.stat and memory.events of it.

Differences from the worker, all recorded in deviations.md:
- The engine runs directly as PID 1, not as a child of `strata-extract`.
- `mutool` and xpdf cannot read a pipe, so they get the file bind-mounted read-only at /in.pdf.
- An engine can get a relaxed limit (`Limits` override), only where the exact limit fails.
"""
import dataclasses
import os
import subprocess
import tempfile
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
B = HERE / ".bench"
NSJAIL = ROOT / ".tools/bin/nsjail"

# crates/strata/src/sandbox.rs, SECCOMP.
SECCOMP = ("ERRNO(1) { io_uring_setup, io_uring_enter, io_uring_register, "
           "ptrace, bpf, mount, umount, pivot_root, unshare, setns, keyctl, add_key, request_key, "
           "perf_event_open, userfaultfd, process_vm_readv, process_vm_writev, init_module, "
           "finit_module, delete_module, kexec_load, kexec_file_load, "
           "socket(domain, type, protocol) { domain != 1 } } DEFAULT ALLOW")


@dataclasses.dataclass(frozen=True)
class Limits:
    """crates/strata/src/sandbox.rs, LIMITS, and the fixed values of `args`."""
    memory: int = 1024 * 1024 * 1024
    cpu_s: int = 60
    wall_s: int = 120
    output: int = 50 * 1024 * 1024
    pids: int = 2
    nofile: int = 32
    as_factor: int = 4


EXACT = Limits()


@dataclasses.dataclass(frozen=True)
class Engine:
    name: str
    cmd: list
    binds: list          # (host path, jail path) read-only
    file_input: bool = False
    limits: Limits = EXACT
    env: tuple = ()      # (name, value) given with nsjail -E; the worker gives none


def engines(limits=None):
    """The seven engines. `limits` maps an engine name to a relaxed `Limits`."""
    limits = limits or {}
    jre, pdfbox = B / "eng/jre", B / "eng/pdfbox"
    rel = HERE / "engines/target/release"
    es = [
        Engine("poppler", ["/usr/bin/pdftotext", "-q", "-enc", "UTF-8", "-eol", "unix", "-", "-"],
               [("/usr/bin/pdftotext", "/usr/bin/pdftotext"), ("/usr/share/poppler", "/usr/share/poppler")]),
        Engine("pdfium", ["/pdfium_text"],
               [(rel / "pdfium_text", "/pdfium_text"), (B / "eng/pdfium/lib", "/pdfium")]),
        Engine("mupdf", ["/mutool", "draw", "-q", "-F", "text", "-o", "-", "/in.pdf"],
               [(B / "src/mupdf/build/release/mutool", "/mutool")], file_input=True),
        Engine("pdf_oxide", ["/oxide_text"], [(rel / "oxide_text", "/oxide_text")]),
        # The JVM cannot read its cgroup with no /proc: heap and GC are set here, and its log is off
        # because it writes to standard output.
        Engine("pdfbox", ["/jre/bin/java", "-XX:-UsePerfData", "-Xss1m", "-Xmx640m", "-XX:+UseSerialGC",
                          "-XX:CICompilerCount=2", "-XX:ReservedCodeCacheSize=64m", "-Xlog:disable",
                          "-Xlog:all=off",
                          "-cp", "/pdfbox/classes:/pdfbox/pdfbox-app-3.0.8.jar", "PdfboxText"],
               [(jre, "/jre"), (pdfbox, "/pdfbox")],
               # glibc resolves $ORIGIN with /proc/self/exe, and the jail has no /proc.
               env=(("LD_LIBRARY_PATH", "/jre/lib:/jre/lib/server"),)),
        # V8 and libuv start threads. --single-threaded and --v8-pool-size=0 needed pids 32, not 8.
        Engine("pdfjs", ["/usr/bin/node", "/pdfjs_text.mjs"],
               [("/usr/bin/node", "/usr/bin/node"), (HERE / "engines/pdfjs_text.mjs", "/pdfjs_text.mjs"),
                (B / "eng/pdfjs/node_modules", "/pdfjs/node_modules")]),
        Engine("xpdf", ["/xpdf", "-q", "-enc", "UTF-8", "-eol", "unix", "/in.pdf", "-"],
               [(B / "src/xpdf/build/xpdf/pdftotext", "/xpdf")], file_input=True),
    ]
    return {e.name: dataclasses.replace(e, limits=limits.get(e.name, EXACT)) for e in es}


def args(e, cgroup, infile=None):
    l = e.limits
    mib = lambda b: str(max(1, b // (1024 * 1024)))
    a = ["-Mo", "-Q", "--use_cgroupv2", "--disable_proc"]
    for k, v in [("--cgroup_mem_max", l.memory), ("--cgroup_mem_swap_max", 0),
                 ("--cgroup_pids_max", l.pids), ("--cgroup_cpu_ms_per_sec", 1000),
                 ("--rlimit_as", mib(l.memory * l.as_factor)), ("--rlimit_cpu", l.cpu_s),
                 ("--rlimit_fsize", 0), ("--rlimit_nofile", l.nofile), ("--rlimit_core", 0),
                 ("--time_limit", l.wall_s + 1), ("--seccomp_string", SECCOMP)]:
        a += [k, str(v)]
    a += ["--cgroupv2_mount", str(cgroup)]
    for d in ["/lib", "/lib64", "/usr/lib", "/usr/lib64"]:
        p = Path(d)
        if p.is_symlink():
            a += ["--symlink", f"{os.readlink(p)}:{d}"]
        elif p.is_dir():
            a += ["--bindmount_ro", d]
    if Path("/etc/ld.so.cache").exists():
        a += ["--bindmount_ro", "/etc/ld.so.cache"]
    for src, dst in e.binds:
        a += ["--bindmount_ro", f"{src}:{dst}"]
    if infile is not None:
        a += ["--bindmount_ro", f"{infile}:/in.pdf"]
    for k, v in e.env:
        a += ["-E", f"{k}={v}"]
    return a + ["--"] + e.cmd


def _read(path, default=""):
    try:
        return Path(path).read_text()
    except OSError:
        return default


def _field(text, key):
    for line in text.splitlines():
        k, _, v = line.partition(" ")
        if k == key:
            return int(v)
    return None


_n = 0
_lock = threading.Lock()
_ready = False


def _init(base):
    """As `Sandbox::from_vars`: the delegated cgroup gives memory, pids and cpu to its children."""
    global _ready
    with _lock:
        if not _ready:
            (base / "cgroup.subtree_control").write_text("+memory +pids +cpu")
            _ready = True


def run(e, pdf_path):
    """Returns dict(stop, code, out (bytes), wall_ms, cpu_ms, peak_mb)."""
    global _n
    base = Path(os.environ["STRATA_CGROUP"])
    _init(base)
    with _lock:
        _n += 1
        cg = base / f"run-{os.getpid()}-{_n}"
    cg.mkdir()
    data = Path(pdf_path).read_bytes()
    try:
        return _run_in(e, cg, data, Path(pdf_path).resolve())
    finally:
        _remove(cg)


def _run_in(e, cg, data, path):
    l = e.limits
    cmd = [str(NSJAIL)] + args(e, cg, path if e.file_input else None)
    t0 = time.perf_counter()
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={})
    out, too_large = bytearray(), False

    def write():
        try:
            if not e.file_input:
                p.stdin.write(data)
        except (BrokenPipeError, OSError):
            pass
        finally:
            try:
                p.stdin.close()
            except OSError:
                pass

    def read():
        nonlocal too_large
        while True:
            chunk = p.stdout.read1(64 * 1024)
            if not chunk:
                return
            out.extend(chunk[: l.output + 1 - len(out)])
            if len(out) > l.output:
                too_large = True
                _kill(cg)
                return

    tw, tr = threading.Thread(target=write), threading.Thread(target=read)
    tw.start(), tr.start()
    deadline = t0 + l.wall_s
    timed_out = False
    tr.join(max(0, deadline - time.perf_counter()))
    if tr.is_alive():
        timed_out = True
    else:
        try:
            p.wait(max(0.01, deadline - time.perf_counter()))
        except subprocess.TimeoutExpired:
            timed_out = True
    if timed_out:
        _kill(cg)
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
    wall = (time.perf_counter() - t0) * 1000
    tr.join(5), tw.join(5)
    for _ in range(50):
        if "populated 0" in _read(cg / "cgroup.events"):
            break
        time.sleep(0.02)
    oom = (_field(_read(cg / "memory.events"), "oom_kill") or 0) > 0
    cpu = (_field(_read(cg / "cpu.stat"), "usage_usec") or 0) / 1000
    peak = int(_read(cg / "memory.peak", "0").strip() or 0) / 2**20
    code = p.returncode
    if oom:
        stop = "memory"
    elif too_large:
        stop = "output"
    elif timed_out or code == 137:
        stop = "timeout"
    elif code is None or code == 255 or code < 0:
        stop = "sandbox"
    elif code >= 128:
        stop = "crash"
    elif code == 0:
        stop = "ok"
    else:
        stop = "exit"
    return dict(stop=stop, code=code, out=bytes(out), wall_ms=round(wall, 2), cpu_ms=round(cpu, 2),
                peak_mb=round(peak, 1))


def _kill(cg):
    try:
        (cg / "cgroup.kill").write_text("1")
    except OSError:
        pass


def _remove(cg):
    for _ in range(50):
        for child in cg.iterdir() if cg.exists() else []:
            if child.is_dir():
                try:
                    child.rmdir()
                except OSError:
                    pass
        try:
            cg.rmdir()
            return
        except OSError:
            time.sleep(0.02)
