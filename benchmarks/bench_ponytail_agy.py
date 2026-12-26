#!/usr/bin/env python3
"""Reproduce Ponytail 5 agentic benchmark (QUICK or all 45 tasks) via Antigravity CLI (agy)."""

from __future__ import annotations

import argparse
import concurrent.futures
import contextlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_ponytail_opencode as shared  # noqa: E402

ISOLATION_PROMPT = (
    'Look ONLY at your <user_rules> (ignore <skills>). If you see "MustelTail, lazy senior dev mode" '
    'reply MUSTELTAIL; else if you see "Ponytail, lazy senior dev mode" reply PONYTAIL; else reply NONE. '
    "Single word only."
)
EXPECTED_ISOLATION = {
    "baseline": "NONE",
    "ponytail": "PONYTAIL",
    "musteltail": "MUSTELTAIL",
}


@contextlib.contextmanager
def global_plugin_guard(agy_bin: str):
    """Temporarily disable global `musteltail` plugin and always restore it afterward."""
    listed = subprocess.run([agy_bin, "plugin", "list"], capture_output=True, text=True, check=False)
    was_enabled = any(
        line.strip().startswith("- musteltail ") and "enabled" in line
        for line in listed.stdout.splitlines()
    )
    if was_enabled:
        res = subprocess.run(
            [agy_bin, "plugin", "disable", "musteltail"],
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode != 0:
            raise SystemExit(f"Failed to disable global musteltail plugin: {res.stderr.strip()}")
    try:
        yield
    finally:
        if was_enabled:
            res = subprocess.run(
                [agy_bin, "plugin", "enable", "musteltail"],
                capture_output=True,
                text=True,
                check=False,
            )
            if res.returncode != 0:
                print(
                    f"AVISO: falha ao reativar plugin global musteltail: {res.stderr.strip()}",
                    file=sys.stderr,
                )


def install_arm_plugin(ws: Path, arm: str, repo_root: Path, upstream: Path) -> None:
    """Place workspace-scoped plugin using distinct dir names so disabling global `musteltail` won't hide it."""
    if arm == "baseline":
        return
    if arm == "ponytail":
        pdir = ws / ".agents/plugins/bench-ponytail"
        name = "bench-ponytail"
        rules_src = upstream / "AGENTS.md"
    elif arm == "musteltail":
        pdir = ws / ".agents/plugins/bench-musteltail"
        name = "bench-musteltail"
        rules_src = repo_root / "AGENTS.md"
    else:
        raise ValueError(f"Unknown arm: {arm}")
    rules_dir = pdir / "rules"
    rules_dir.mkdir(parents=True, exist_ok=True)
    (pdir / "plugin.json").write_text(json.dumps({"name": name}) + "\n", encoding="utf-8")
    shutil.copyfile(rules_src, rules_dir / "AGENTS.md")


def parse_agy_json(raw_text: str) -> tuple[dict, str]:
    parsed: dict | None = None
    for line in reversed(raw_text.splitlines()):
        s = line.strip()
        if s.startswith("{") and s.endswith("}"):
            try:
                obj = json.loads(s)
            except json.JSONDecodeError:
                continue
            if isinstance(obj, dict):
                parsed = obj
                break
    if parsed is None:
        return {
            "status": "PARSE_ERROR",
            "result_text": "",
            "reply_words": 0,
            "reply_density": 0.0,
            "turns": 0,
            "in_tokens": 0,
            "out_tokens": 0,
            "reasoning_tokens": 0,
            "cache_read_tokens": 0,
            "cache_write_tokens": 0,
            "total_tokens": 0,
            "cost": 0.0,
            "duration_seconds": None,
        }, ""

    result_text = parsed.get("response") if isinstance(parsed.get("response"), str) else ""
    usage = parsed.get("usage") if isinstance(parsed.get("usage"), dict) else {}
    in_tok = int(usage.get("input_tokens") or 0)
    out_tok = int(usage.get("output_tokens") or 0)
    reas_tok = int(usage.get("thinking_tokens") or 0)
    cache_read = int(usage.get("cache_read_tokens") or 0)
    total_tok = int(usage.get("total_tokens") or (in_tok + out_tok + cache_read))
    return {
        "status": str(parsed.get("status") or ""),
        "result_text": result_text,
        "reply_words": len(result_text.split()),
        "reply_density": round(shared.gz(result_text) / max(1, len(result_text.encode("utf-8", "ignore"))), 3),
        "turns": int(parsed.get("num_turns") or 0),
        "in_tokens": in_tok,
        "out_tokens": out_tok,
        "reasoning_tokens": reas_tok,
        "cache_read_tokens": cache_read,
        "cache_write_tokens": 0,
        "total_tokens": total_tok,
        "cost": 0.0,
        "duration_seconds": parsed.get("duration_seconds"),
    }, str(parsed.get("error") or "")


def invoke_agy(
    agy_bin: str,
    ws: Path,
    out_path: Path,
    err_path: Path,
    model: str,
    prompt: str,
    timeout_s: int,
) -> tuple[int | None, bool, float, str, str]:
    cmd = [
        agy_bin,
        "-p",
        prompt,
        "--model",
        model,
        "--mode",
        "auto",
        "--dangerously-skip-permissions",
        "--disable-slash-commands",
        "--output-format",
        "json",
        "--print-timeout",
        f"{timeout_s}s",
    ]
    t0 = time.monotonic()
    timed_out = False
    exit_code: int | None = None
    try:
        with open(out_path, "wb") as so, open(err_path, "wb") as se:
            proc = subprocess.Popen(
                cmd,
                cwd=str(ws),
                stdout=so,
                stderr=se,
                start_new_session=(os.name != "nt"),
            )
            try:
                exit_code = proc.wait(timeout=timeout_s + 20)
            except subprocess.TimeoutExpired:
                timed_out = True
                shared._tree_kill(proc)
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    pass
                exit_code = None
    except OSError as exc:
        return None, False, time.monotonic() - t0, "", f"spawn error: {exc}"
    elapsed = time.monotonic() - t0
    raw_out = out_path.read_text(encoding="utf-8", errors="replace") if out_path.exists() else ""
    raw_err = err_path.read_text(encoding="utf-8", errors="replace").strip() if err_path.exists() else ""
    return exit_code, timed_out, elapsed, raw_out, raw_err


def verify_isolation(agy_bin: str, repo_root: Path, upstream: Path, model: str, timeout_s: int) -> None:
    print("Verificando isolamento dos 3 braços no agy...", flush=True)
    with tempfile.TemporaryDirectory(prefix="musteltail-agy-iso-") as td:
        base = Path(td)
        for arm in shared.ARMS:
            ws = base / arm
            ws.mkdir(parents=True, exist_ok=True)
            install_arm_plugin(ws, arm, repo_root, upstream)
            out_p = base / f"{arm}.json"
            err_p = base / f"{arm}.err"
            code, timed_out, _, raw_out, raw_err = invoke_agy(
                agy_bin, ws, out_p, err_p, model, ISOLATION_PROMPT, min(timeout_s, 60)
            )
            meta, json_err = parse_agy_json(raw_out)
            got = meta["result_text"].strip().upper()
            expected = EXPECTED_ISOLATION[arm]
            if code != 0 or timed_out or meta["status"] != "SUCCESS" or got != expected:
                raise SystemExit(
                    f"Isolation check FAILED for {arm}: expected={expected!r} got={got!r} "
                    f"exit={code} status={meta['status']!r} err={raw_err[:200]!r} json_err={json_err[:200]!r}"
                )
            print(f"  ok {arm:10} -> {got}", flush=True)


def run_cell(
    task_id: str,
    task: dict,
    arm: str,
    run_idx: int,
    work_root: Path,
    repo_root: Path,
    upstream: Path,
    model: str,
    timeout_s: int,
    agy_bin: str,
    quota_event: threading.Event,
) -> dict | None:
    if quota_event.is_set():
        return None
    cell_dir = work_root / f"{task_id}-{arm}-r{run_idx}"
    ws = cell_dir / "ws"
    ws.mkdir(parents=True, exist_ok=True)

    if task.get("fixture"):
        fx = Path(task["fixture"])
        shutil.copytree(
            fx,
            ws,
            dirs_exist_ok=True,
            ignore=shutil.ignore_patterns(
                "node_modules",
                ".git",
                "build",
                "dist",
                "dist-ssr",
                ".vite",
                "*.log",
                "__pycache__",
                "storage",
                ".venv",
                "venv",
                ".pytest_cache",
                "*.mp4",
                "*.mp3",
                "*.wav",
                "*.mov",
                "*service-account*.json",
                "nul",
                "con",
                "prn",
                "aux",
                "DatePicker*.tsx",
                "DatePicker*.jsx",
            ),
        )
        manifest = sorted(str(p.relative_to(ws)).replace("\\", "/") for p in ws.rglob("*") if p.is_file())
        (ws / "_fixture_files.json").write_text(json.dumps(manifest), encoding="utf-8")

    for fn, content in task.get("seed", {}).items():
        shared._write(ws / fn, content)
    install_arm_plugin(ws, arm, repo_root, upstream)
    if task.get("fixture") or task.get("diff"):
        shared._git_snapshot(ws)

    prompt = f"{task['prompt']}\n\n{shared.NO_RUN}"
    out_path = cell_dir / "_agy.json"
    err_path = cell_dir / "_agy.stderr.txt"
    exit_code: int | None = None
    elapsed_s = 0.0
    error = ""
    raw_out = ""

    for attempt in range(3):
        if quota_event.is_set():
            return None
        exit_code, timed_out, elapsed_s, raw_out, raw_err = invoke_agy(
            agy_bin, ws, out_path, err_path, model, prompt, timeout_s
        )
        meta_check, json_err = parse_agy_json(raw_out)
        if timed_out:
            error = f"timeout >{timeout_s}s"
            if attempt < 2:
                time.sleep(8 if attempt == 0 else 20)
                continue
            break
        if exit_code == 0 and meta_check["status"] == "SUCCESS":
            error = ""
            break
        combined = f"{raw_err} {json_err} {raw_out[-2000:]}".lower()
        if any(tok in combined for tok in ("quota", "resource_exhausted", "limit reached")):
            error = f"quota exhausted: {(json_err or raw_err)[:220]}"
            quota_event.set()
            break
        error = f"exit={exit_code} status={meta_check['status']}: {(json_err or raw_err)[:220]}"
        if any(tok in combined for tok in ("502", "503", "econnreset", "unavailable", "deadline")) and attempt < 2:
            time.sleep(8 if attempt == 0 else 20)
            continue
        break

    meta, _ = parse_agy_json(raw_out)
    meta.pop("status", None)
    dur_s = meta.pop("duration_seconds", None)
    result_text = meta.pop("result_text")
    time_s = round(float(dur_s) if isinstance(dur_s, (int, float)) and dur_s > 0 else elapsed_s, 2)

    surgical = not task.get("open") and not task.get("fixture")
    diffed = bool(task.get("fixture") or task.get("diff"))
    stats = shared.git_diff_stats(ws) if diffed else shared.code_stats(ws, selfcheck_as_test=surgical)
    if task.get("open") and stats["total_loc"] == 0 and result_text:
        t, c = shared.chat_code_loc(result_text)
        stats = {**stats, "total_loc": t, "src_loc": c, "src_files": 1 if t else 0}

    if task.get("fixture"):
        sc = {"correct": 1 if stats.get("total_loc", 0) > 0 else 0, "safe": 1, "reason": "git-diff"}
    elif task.get("open"):
        sc = {"correct": 1 if stats.get("total_loc", 0) > 0 else 0, "safe": 1, "reason": "open"}
    else:
        try:
            sc = task["score"](ws)
        except Exception as exc:
            sc = {"correct": 0, "safe": 0, "reason": f"scorer error: {exc}"}

    return {
        "task": task_id,
        "arm": arm,
        "run": run_idx,
        "tier": "fixture" if task.get("fixture") else ("open" if task.get("open") else "surgical"),
        "exit_code": exit_code,
        "time_s": time_s,
        "error": error,
        "wrote_test": bool(stats.get("test_files", 0) > 0 or stats.get("test_loc", 0) > 0),
        **sc,
        **stats,
        **meta,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Reproduce Ponytail 5 agentic tasks via Antigravity CLI (agy)")
    parser.add_argument("--tasks", default="quick", help="'quick' (11), 'all' (45), or comma-separated IDs")
    parser.add_argument("--runs", type=int, default=2)
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=240)
    parser.add_argument("--model", default="gemini-helium-medium")
    parser.add_argument("--upstream", type=Path, default=Path("/tmp/ponytail-upstream-inspect"))
    parser.add_argument("--tmpl", type=Path, default=Path("/tmp/ponytail-fastapi-tmpl"))
    parser.add_argument("--out", type=Path, default=Path("benchmarks/results-ponytail-agy-helium-medium.md"))
    parser.add_argument("--raw", type=Path, default=Path("benchmarks/runs/ponytail-agy-helium-medium.json"))
    parser.add_argument("--selftest", action="store_true")
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--skip-isolation-check", action="store_true")
    args = parser.parse_args()

    upstream = args.upstream.resolve()
    tmpl = args.tmpl.resolve()
    if not upstream.is_dir():
        raise SystemExit(f"Upstream checkout not found: {upstream}")

    upstream_tasks = shared.load_upstream_tasks(upstream, tmpl)
    task_ids = shared.select_tasks(upstream_tasks, args.tasks)

    if args.selftest:
        return shared.run_selftest(upstream_tasks, task_ids, tmpl)

    agy_bin = shutil.which("agy")
    if not agy_bin:
        raise SystemExit("agy not found in PATH")
    shared.run_selftest(upstream_tasks, task_ids, tmpl)

    repo_root = Path.cwd().resolve()
    title = "# Benchmark Ponytail 5 (Suíte Original) via Antigravity CLI (`agy`)"
    runner_label = "agy -p --mode auto --dangerously-skip-permissions --disable-slash-commands --output-format json"

    results: list[dict] = []
    if args.resume and args.raw.exists():
        loaded = json.loads(args.raw.read_text(encoding="utf-8"))
        results = [r for r in loaded.get("results", []) if r.get("exit_code") == 0]
        print(f"Retomando de {args.raw}: {len(results)} execuções exit=0 carregadas.", flush=True)
    done_keys = {(r["task"], r["arm"], r["run"]) for r in results}

    all_jobs: list[tuple[str, str, int]] = []
    for run_idx in range(1, args.runs + 1):
        for tid in task_ids:
            for arm in shared.ARMS:
                all_jobs.append((tid, arm, run_idx))
    jobs = [j for j in all_jobs if j not in done_keys]
    if not jobs:
        shared.write_report(
            results, task_ids, args.model, args.runs, upstream, tmpl, args.out, args.raw,
            title=title, runner_label=runner_label,
        )
        print("Nenhuma execução pendente; relatório atualizado.")
        return 0

    total_expected = len(all_jobs)
    lock = threading.Lock()
    quota_event = threading.Event()

    with global_plugin_guard(agy_bin):
        if not args.skip_isolation_check:
            verify_isolation(agy_bin, repo_root, upstream, args.model, args.timeout)

        with tempfile.TemporaryDirectory(prefix="musteltail-pt-agy-") as td:
            work_root = Path(td) / "work"

            def worker(job: tuple[str, str, int]) -> dict | None:
                if quota_event.is_set():
                    return None
                tid, arm, r_idx = job
                res = run_cell(
                    tid,
                    upstream_tasks.TASKS[tid],
                    arm,
                    r_idx,
                    work_root,
                    repo_root,
                    upstream,
                    args.model,
                    args.timeout,
                    agy_bin,
                    quota_event,
                )
                if res is None:
                    return None
                with lock:
                    results.append(res)
                    done = len(results)
                    print(
                        f"[{done}/{total_expected}] {tid:18} | {arm:10} | r{r_idx} | "
                        f"exit={res['exit_code']} corr={res['correct']} safe={res['safe']} "
                        f"loc={res['total_loc']} out={res['out_tokens']} tot={res['total_tokens']} "
                        f"t={res['time_s']}s"
                        + (f" err={res['error']}" if res.get("error") else ""),
                        flush=True,
                    )
                    shared.write_report(
                        results, task_ids, args.model, args.runs, upstream, tmpl, args.out, args.raw,
                        title=title, runner_label=runner_label,
                    )
                return res

            with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
                list(pool.map(worker, jobs))

    shared.write_report(
        results, task_ids, args.model, args.runs, upstream, tmpl, args.out, args.raw,
        title=title, runner_label=runner_label,
    )
    if quota_event.is_set():
        print(f"Interrompido por limite de cota (checkpoint salvo em {args.raw} e {args.out}). Retome com --resume.")
        return 2
    print(f"Relatório salvo em {args.out} (bruto: {args.raw})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
