"""Run the existing strict capsule verifier under real Linux process limits."""
import argparse
import json
import os
from pathlib import Path
import resource
import signal
import subprocess
import sys
import tempfile
import time


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--julian", type=Path, required=True)
    parser.add_argument("--capsule", type=Path, required=True)
    parser.add_argument("--memory-mb", type=int, default=512)
    parser.add_argument("--cpu-seconds", type=int, default=30)
    parser.add_argument("--wall-seconds", type=int, default=45)
    parser.add_argument("--worker-report", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not (128 <= args.memory_mb <= 4096 and 1 <= args.cpu_seconds <= 120 and 1 <= args.wall_seconds <= 180):
        parser.error("unsupported resource limit")
    if args.worker_report:
        resource.setrlimit(resource.RLIMIT_AS, (args.memory_mb * 1024**2,) * 2)
        resource.setrlimit(resource.RLIMIT_CPU, (args.cpu_seconds,) * 2)
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        resource.setrlimit(resource.RLIMIT_FSIZE, (2 * 1024**2,) * 2)
        resource.setrlimit(resource.RLIMIT_NOFILE, (64, 64))
        os.execve(str(args.julian.resolve()), [str(args.julian.resolve()), "memory", "verify",
                  str(args.capsule.absolute()), "--report", str(args.worker_report)], {"PATH": os.defpath})
    started = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="ph-capsule-worker-") as directory:
        report = Path(directory)/"verification.json"
        command = [sys.executable, str(Path(__file__).resolve()), "--julian", str(args.julian.resolve()),
                   "--capsule", str(args.capsule.absolute()), "--memory-mb", str(args.memory_mb),
                   "--cpu-seconds", str(args.cpu_seconds), "--worker-report", str(report)]
        with subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                              start_new_session=True) as child:
            try:
                code = child.wait(timeout=args.wall_seconds)
            except BaseException:
                try: os.killpg(child.pid, signal.SIGKILL)
                except ProcessLookupError: pass
                child.wait()
                raise
        result = {"schema": "power-house/isolated-capsule-verification/v1", "accepted": False,
                  "exit_code": code, "address_space_limit_bytes": args.memory_mb * 1024**2,
                  "cpu_limit_seconds": args.cpu_seconds,
                  "peak_rss_kib": resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
                  "elapsed_ms": round((time.monotonic()-started)*1000)}
        if code == 0 and report.is_file() and report.stat().st_size <= 1024**2:
            verification = json.loads(report.read_bytes())
            result["accepted"] = all(verification.get(k) is True for k in ("core_valid", "rootprint_valid", "replay_valid"))
            result["capsule_digest"] = verification.get("capsule_digest")
        print(json.dumps(result, sort_keys=True))
        return 0 if result["accepted"] else 2


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, ValueError, subprocess.TimeoutExpired):
        print(json.dumps({"schema": "power-house/isolated-capsule-verification/v1", "accepted": False}))
        raise SystemExit(2)
