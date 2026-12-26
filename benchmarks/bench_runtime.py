#!/usr/bin/env python3
"""Local runtime benchmark: MustelTail (Rust) vs Ponytail (Node.js/Bash)."""

from __future__ import annotations

import argparse
import math
import os
import shutil
import statistics
import subprocess
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path


@dataclass
class BenchResult:
    name: str
    mt_p50_ms: float
    mt_p95_ms: float
    mt_rss_mb: float
    pt_p50_ms: float | None
    pt_p95_ms: float | None
    pt_rss_mb: float | None
    pt_note: str = ""
    mt_note: str = ""


def percentile(values: list[float], p: float) -> float:
    ordered = sorted(values)
    idx = min(len(ordered) - 1, max(0, math.ceil((p / 100.0) * len(ordered)) - 1))
    return ordered[idx]


def dir_size_bytes(path: Path) -> int:
    total = 0
    for root, _, files in os.walk(path):
        for name in files:
            fp = Path(root) / name
            if not fp.is_symlink():
                total += fp.stat().st_size
    return total


def base_env(tmp: Path, plugin_root: Path, extra: dict[str, str] | None = None) -> dict[str, str]:
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": str(tmp / "home"),
        "USERPROFILE": str(tmp / "home"),
        "XDG_CONFIG_HOME": str(tmp / "xdg"),
        "CLAUDE_CONFIG_DIR": str(tmp / "claude"),
        "MUSTELTAIL_PLUGIN_ROOT": str(plugin_root),
        "CLAUDE_PLUGIN_ROOT": str(plugin_root),
    }
    if extra:
        env.update(extra)
    return env


def run_once(
    cmd: list[str],
    env: dict[str, str],
    cwd: Path,
    stdin_bytes: bytes,
    timeout_s: float,
) -> tuple[float, int | None, bool, bytes]:
    start = time.perf_counter_ns()
    try:
        res = subprocess.run(
            cmd,
            input=stdin_bytes,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            cwd=cwd,
            timeout=timeout_s,
            check=False,
        )
        elapsed_ms = (time.perf_counter_ns() - start) / 1_000_000.0
        return elapsed_ms, res.returncode, False, res.stderr
    except subprocess.TimeoutExpired:
        elapsed_ms = (time.perf_counter_ns() - start) / 1_000_000.0
        return elapsed_ms, None, True, b"timeout"


def measure_rss_mb(
    time_bin: str | None,
    cmd: list[str],
    env: dict[str, str],
    cwd: Path,
    stdin_bytes: bytes,
    rss_runs: int,
    timeout_s: float,
) -> float | None:
    if not time_bin:
        return None
    samples_kb: list[float] = []
    for _ in range(rss_runs):
        try:
            res = subprocess.run(
                [time_bin, "-f", "%M", *cmd],
                input=stdin_bytes,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.PIPE,
                env=env,
                cwd=cwd,
                timeout=timeout_s,
                check=False,
            )
            last = res.stderr.decode("utf-8", errors="replace").strip().splitlines()
            if last and last[-1].isdigit():
                samples_kb.append(float(last[-1]))
        except subprocess.TimeoutExpired:
            return None
    if not samples_kb:
        return None
    return statistics.median(samples_kb) / 1024.0


def measure_side(
    cmd: list[str],
    env: dict[str, str],
    cwd: Path,
    stdin_bytes: bytes,
    runs: int,
    warmup: int,
    rss_runs: int,
    timeout_s: float,
    time_bin: str | None,
    allow_timeout: bool = False,
) -> tuple[float | None, float | None, float | None, str]:
    for _ in range(warmup):
        _, code, timed_out, err = run_once(cmd, env, cwd, stdin_bytes, timeout_s)
        if timed_out:
            if allow_timeout:
                return None, None, None, f"TIMEOUT (>{int(timeout_s * 1000)}ms)"
            raise RuntimeError(f"Command timed out during warmup: {cmd}")
        if code != 0:
            raise RuntimeError(f"Command failed (exit {code}) during warmup: {cmd}\n{err.decode(errors='replace')}")

    samples: list[float] = []
    timeouts = 0
    for _ in range(runs):
        ms, code, timed_out, err = run_once(cmd, env, cwd, stdin_bytes, timeout_s)
        if timed_out:
            timeouts += 1
            if not allow_timeout:
                raise RuntimeError(f"Command timed out: {cmd}")
            continue
        if code != 0:
            raise RuntimeError(f"Command failed (exit {code}): {cmd}\n{err.decode(errors='replace')}")
        samples.append(ms)

    if not samples:
        return None, None, None, f"TIMEOUT (>{int(timeout_s * 1000)}ms)"

    rss = measure_rss_mb(time_bin, cmd, env, cwd, stdin_bytes, rss_runs, timeout_s)
    note = f"{timeouts}/{runs} timeouts" if timeouts else ""
    return statistics.median(samples), percentile(samples, 95), rss, note


def setup_iso_dir(root: Path, flag_mode: str | None = None) -> Path:
    for sub in ("home", "xdg", "claude"):
        (root / sub).mkdir(parents=True, exist_ok=True)
    if flag_mode:
        (root / "claude" / ".musteltail-active").write_text(flag_mode, encoding="utf-8")
        (root / "claude" / ".ponytail-active").write_text(flag_mode, encoding="utf-8")
    return root


def main() -> int:
    parser = argparse.ArgumentParser(description="Benchmark MustelTail (Rust) vs Ponytail (Node.js/Bash)")
    parser.add_argument("--runs", type=int, default=50)
    parser.add_argument("--warmup", type=int, default=5)
    parser.add_argument("--rss-runs", type=int, default=5)
    parser.add_argument("--upstream", type=Path, default=Path("/tmp/ponytail-upstream-inspect"))
    parser.add_argument("--bin", dest="mt_bin", type=Path, default=Path("target/release/musteltail"))
    parser.add_argument("--out", type=Path, default=Path("benchmarks/results-runtime.md"))
    args = parser.parse_args()

    repo_root = Path.cwd().resolve()
    mt_bin = (repo_root / args.mt_bin).resolve() if not args.mt_bin.is_absolute() else args.mt_bin
    upstream = args.upstream.resolve()
    node_bin = shutil.which("node")
    bash_bin = shutil.which("bash")
    time_bin = shutil.which("/usr/bin/time") or shutil.which("time")

    if not mt_bin.is_file():
        raise SystemExit(f"MustelTail binary not found: {mt_bin}")
    if not upstream.is_dir():
        raise SystemExit(f"Upstream checkout not found: {upstream}")
    if not node_bin:
        raise SystemExit("node not found in PATH")
    if not bash_bin:
        raise SystemExit("bash not found in PATH")

    scenarios: list[dict] = [
        {
            "name": "mode-tracker (no-op)",
            "mt_cmd": [str(mt_bin), "mode-tracker"],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-mode-tracker.js")],
            "mt_stdin": b'{"prompt":"explain this function"}',
            "pt_stdin": b'{"prompt":"explain this function"}',
            "cwd": repo_root,
        },
        {
            "name": "mode-tracker (switch ultra)",
            "mt_cmd": [str(mt_bin), "mode-tracker"],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-mode-tracker.js")],
            "mt_stdin": b'{"prompt":"/musteltail ultra"}',
            "pt_stdin": b'{"prompt":"/ponytail ultra"}',
            "cwd": repo_root,
        },
        {
            "name": "activate (MAP=0)",
            "mt_cmd": [str(mt_bin), "activate"],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-activate.js")],
            "mt_stdin": b'{"source":"startup"}',
            "pt_stdin": b'{"source":"startup"}',
            "mt_env": {"MUSTELTAIL_MAP": "0"},
            "pt_env": {"PONYTAIL_MAP": "0"},
            "cwd": repo_root,
        },
        {
            "name": "activate (com map)",
            "mt_cmd": [str(mt_bin), "activate"],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-activate.js")],
            "mt_stdin": b'{"source":"startup"}',
            "pt_stdin": b'{"source":"startup"}',
            "cwd": repo_root,
        },
        {
            "name": "map (codebase scan)",
            "mt_cmd": [str(mt_bin), "map", str(repo_root)],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-map.js"), str(repo_root)],
            "mt_stdin": b"",
            "pt_stdin": b"",
            "cwd": repo_root,
        },
        {
            "name": "subagent (matcher match)",
            "mt_cmd": [str(mt_bin), "subagent"],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-subagent.js")],
            "mt_stdin": b'{"agent_type":"General"}',
            "pt_stdin": b'{"agent_type":"General"}',
            "flag_mode": "full",
            "mt_env": {"MUSTELTAIL_SUBAGENT_MATCHER": "explore|general"},
            "pt_env": {"PONYTAIL_SUBAGENT_MATCHER": "explore|general"},
            "cwd": repo_root,
        },
        {
            "name": "subagent (ReDoS (a+)+$)",
            "mt_cmd": [str(mt_bin), "subagent"],
            "pt_cmd": [node_bin, str(upstream / "hooks/ponytail-subagent.js")],
            "mt_stdin": ('{"agent_type":"' + "a" * 26 + '!"}').encode(),
            "pt_stdin": ('{"agent_type":"' + "a" * 26 + '!"}').encode(),
            "flag_mode": "full",
            "mt_env": {"MUSTELTAIL_SUBAGENT_MATCHER": "(a+)+$"},
            "pt_env": {"PONYTAIL_SUBAGENT_MATCHER": "(a+)+$"},
            "cwd": repo_root,
            "runs": 5,
            "warmup": 1,
            "rss_runs": 3,
            "timeout_s": 3.0,
            "allow_timeout": True,
        },
        {
            "name": "statusline (badge ultra)",
            "mt_cmd": [str(mt_bin), "statusline"],
            "pt_cmd": [bash_bin, str(upstream / "hooks/ponytail-statusline.sh")],
            "mt_stdin": b"",
            "pt_stdin": b"",
            "flag_mode": "ultra",
            "cwd": repo_root,
        },
        {
            "name": "check-rule-copies",
            "mt_cmd": [str(mt_bin), "check-rule-copies", "--root", str(repo_root)],
            "pt_cmd": [node_bin, str(upstream / "scripts/check-rule-copies.js")],
            "mt_stdin": b"",
            "pt_stdin": b"",
            "mt_cwd": repo_root,
            "pt_cwd": upstream,
        },
        {
            "name": "check-versions",
            "mt_cmd": [str(mt_bin), "check-versions", "--root", str(repo_root)],
            "pt_cmd": [node_bin, str(upstream / "scripts/check-versions.js")],
            "mt_stdin": b"",
            "pt_stdin": b"",
            "mt_cwd": repo_root,
            "pt_cwd": upstream,
        },
    ]

    results: list[BenchResult] = []
    with tempfile.TemporaryDirectory(prefix="musteltail-bench-rt-") as td:
        td_path = Path(td)
        for idx, sc in enumerate(scenarios):
            iso_mt = setup_iso_dir(td_path / f"mt-{idx}", sc.get("flag_mode"))
            iso_pt = setup_iso_dir(td_path / f"pt-{idx}", sc.get("flag_mode"))
            runs = sc.get("runs", args.runs)
            warmup = sc.get("warmup", args.warmup)
            rss_runs = sc.get("rss_runs", args.rss_runs)
            timeout_s = sc.get("timeout_s", 10.0)
            allow_timeout = sc.get("allow_timeout", False)

            mt_env = base_env(iso_mt, repo_root, sc.get("mt_env"))
            pt_env = base_env(iso_pt, upstream, sc.get("pt_env"))
            mt_cwd = sc.get("mt_cwd") or sc["cwd"]
            pt_cwd = sc.get("pt_cwd") or sc["cwd"]

            print(f"[{idx + 1}/{len(scenarios)}] {sc['name']} ...", flush=True)
            mt_p50, mt_p95, mt_rss, mt_note = measure_side(
                sc["mt_cmd"], mt_env, mt_cwd, sc["mt_stdin"],
                runs, warmup, rss_runs, timeout_s, time_bin, allow_timeout,
            )
            pt_p50, pt_p95, pt_rss, pt_note = measure_side(
                sc["pt_cmd"], pt_env, pt_cwd, sc["pt_stdin"],
                runs, warmup, rss_runs, timeout_s, time_bin, allow_timeout,
            )
            results.append(
                BenchResult(
                    name=sc["name"],
                    mt_p50_ms=mt_p50 if mt_p50 is not None else -1.0,
                    mt_p95_ms=mt_p95 if mt_p95 is not None else -1.0,
                    mt_rss_mb=mt_rss if mt_rss is not None else -1.0,
                    pt_p50_ms=pt_p50,
                    pt_p95_ms=pt_p95,
                    pt_rss_mb=pt_rss,
                    pt_note=pt_note,
                    mt_note=mt_note,
                )
            )

    mt_size_mb = mt_bin.stat().st_size / (1024 * 1024)
    node_size_mb = Path(os.path.realpath(node_bin)).stat().st_size / (1024 * 1024)
    pt_hooks_kb = dir_size_bytes(upstream / "hooks") / 1024
    pt_scripts_kb = dir_size_bytes(upstream / "scripts") / 1024
    node_ver = subprocess.check_output([node_bin, "--version"], text=True).strip()
    rustc_ver = subprocess.check_output(["rustc", "--version"], text=True).strip()

    lines = [
        "# Benchmark de Runtime — MustelTail (Rust) vs Ponytail (Node.js/Bash)",
        "",
        f"- **Data:** {time.strftime('%Y-%m-%d %H:%M:%S %Z')}",
        f"- **Ambiente:** Linux (`{os.uname().machine}`), `{rustc_ver}`, Node.js `{node_ver}`",
        f"- **Repetições:** {args.runs} execuções + {args.warmup} warmup por cenário (ReDoS: 5 execuções + 1 warmup, timeout 3 s)",
        f"- **Binário MustelTail:** `{args.mt_bin}` (`{mt_size_mb:.2f} MB`, standalone, sem runtime externo)",
        f"- **Upstream Ponytail:** `{upstream}` (`v5.4.0 + 4`, `hooks/` = `{pt_hooks_kb:.1f} KB`, `scripts/` = `{pt_scripts_kb:.1f} KB` + binário `node` = `{node_size_mb:.1f} MB`)",
        "",
        "| Cenário | MustelTail p50 (ms) | MustelTail p95 (ms) | Ponytail p50 (ms) | Ponytail p95 (ms) | Speedup (p50) | MustelTail RSS (MB) | Ponytail RSS (MB) |",
        "|---|--:|--:|--:|--:|--:|--:|--:|",
    ]
    for r in results:
        mt_p50_s = f"{r.mt_p50_ms:.2f}" if r.mt_p50_ms >= 0 else r.mt_note
        mt_p95_s = f"{r.mt_p95_ms:.2f}" if r.mt_p95_ms >= 0 else "—"
        mt_rss_s = f"{r.mt_rss_mb:.1f}" if r.mt_rss_mb >= 0 else "—"
        if r.pt_p50_ms is not None and r.pt_p95_ms is not None:
            pt_p50_s = f"{r.pt_p50_ms:.2f}"
            pt_p95_s = f"{r.pt_p95_ms:.2f}"
            speedup = f"**{r.pt_p50_ms / r.mt_p50_ms:.1f}x**" if r.mt_p50_ms > 0 else "—"
        else:
            pt_p50_s = r.pt_note or "—"
            pt_p95_s = "—"
            speedup = "N/A (timeout)"
        pt_rss_s = f"{r.pt_rss_mb:.1f}" if r.pt_rss_mb is not None else "—"
        lines.append(
            f"| {r.name} | {mt_p50_s} | {mt_p95_s} | {pt_p50_s} | {pt_p95_s} | {speedup} | {mt_rss_s} | {pt_rss_s} |"
        )

    lines.extend([
        "",
        "## Notas",
        "",
        "- Cada execução rodou com `HOME`, `USERPROFILE`, `XDG_CONFIG_HOME` e `CLAUDE_CONFIG_DIR` isolados em pasta temporária.",
        "- `activate (com map)` e `map (codebase scan)` escanearam o mesmo diretório (`MustelTail`) nos dois lados.",
        "- No cenário `subagent (ReDoS (a+)+$)`, o Ponytail usa `vm.runInNewContext` com timeout interno (fail-open); o MustelTail usa a crate `regex` (autômato linear O(n)).",
        "- `statusline` compara um processo Rust (`musteltail statusline`) contra `bash hooks/ponytail-statusline.sh` (que também faz fork de `head`, `tr`).",
    ])

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"Relatório salvo em {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
