# Deviations from the sandbox of the worker (#164)

`jail.py` uses the flags, seccomp policy, limits, read-only root, empty environment and output cap of `crates/strata/src/sandbox.rs`. Each difference is in this file. A difference that an engine needs is a finding: production needs it too.

## For each engine

| Engine | Difference | Why | Effect on production |
|---|---|---|---|
| All | The engine runs as PID 1. In the worker, `strata-extract` is PID 1 and starts the parser. | The bench measures the engine, not `strata-extract`. | None. A program that `strata-extract` starts gets one fewer process than these figures. |
| MuPDF `mutool` | The file is bind-mounted read-only at `/in.pdf`, not given on standard input. | `mutool` has no `-` input. `/dev/stdin` needs `/proc`, which the jail does not have, and with a pipe `mutool` stops with "cannot seek". `rlimit_fsize 0` blocks a temporary file in the jail. | The worker must bind-mount the file read-only into the jail for `robust`. This changes 0007 and design 0161. |
| xpdf `pdftotext` 4.06 | The same as `mutool`. | With `-` as input, xpdf gives no output and exit 0. With a pipe on `/dev/stdin`, the same. | The same as `mutool`, if xpdf ever takes a value. |
| PDFBox | `pids.max` 16, not 2. | The JVM starts threads (GC, compiler, signal and reference handlers). With 2 it stops at the start with exit 1. | The sandbox of this engine needs `pids.max` 16. |
| PDFBox | `LD_LIBRARY_PATH=/jre/lib:/jre/lib/server` with nsjail `-E`. | The JRE finds `libjli.so` through `$ORIGIN`, and glibc resolves `$ORIGIN` of the program with `/proc/self/exe`. | The worker must give this variable for this engine. |
| PDFBox | JVM flags: `-Xmx640m -XX:+UseSerialGC -XX:CICompilerCount=2 -XX:ReservedCodeCacheSize=64m -Xlog:disable -Xlog:all=off -XX:-UsePerfData`. | With no `/proc`, the JVM cannot read its cgroup, so it sizes the heap from the memory of the machine. Then it needs `rlimit_as` above 4 GB and `pids.max` 32. The JVM also writes its warnings to standard output, into the text. | Production must set the same flags. |
| pdf.js | `pids.max` 16, not 2. | Node starts threads. With 2 it does not stop: it waits until the wall limit (120 s). With 8 the two-page probe file works, but 84 of the 108 files of #104 stop with SIGSEGV (exit 139) when Node cannot start a thread. With `--single-threaded --v8-pool-size=0` the probe file needs 32. | The sandbox of this engine needs `pids.max` 16. A limit that is too low gives a timeout or a crash, not an error. |

## For all runs

- `STRATA_CGROUP` is a delegated scope of the systemd user manager (`scripts/in-cgroup.sh`), as for `make dev`.
- Eight runs at a time. Each run has `cpu.max` of one CPU, as in the worker. The time figures for `fast` come from a serial run (rules.md).
- Poppler and Node are the system packages of this machine (Arch). The other engines are pinned in `versions.txt`.
