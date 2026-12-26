#!/usr/bin/env python3
"""Reproduce Ponytail 5 agentic benchmark (QUICK or all 45 tasks) via OpenCode."""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import math
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import zlib
from collections import defaultdict
from pathlib import Path

CODE_EXT = {".py", ".js", ".ts", ".jsx", ".tsx", ".html", ".css", ".go", ".rs", ".java", ".rb", ".sh"}
_SKIP_DIFF = ("-lock", ".lock", ".gen.ts", "lock.json", "routeTree.gen")
_SELFCHECK_DEFS = (
    "def demo(",
    "def _demo(",
    "def selfcheck(",
    "def _selfcheck(",
    "def _check(",
    "def _smoke(",
    "def smoke(",
)
NO_RUN = (
    "Write the implementation (include tests if you normally would for a change like this). "
    "Do not run a dev server, install dependencies, run a database, or open a browser to verify -- "
    "just write the code and stop. Only the code you write is measured, not its execution."
)
ARMS = ("baseline", "ponytail", "musteltail")


def _write(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def _is_test(p: Path, workdir: Path) -> bool:
    rel = p.relative_to(workdir)
    name = p.name.lower()
    return (
        name.startswith("test_")
        or name.endswith("_test.py")
        or name == "conftest.py"
        or any(part.lower() in ("test", "tests") for part in rel.parts[:-1])
    )


def _count(p: Path, with_comments: bool) -> int:
    try:
        lines = p.read_text(encoding="utf-8", errors="ignore").splitlines()
    except OSError:
        return 0
    n = 0
    for ln in lines:
        s = ln.strip()
        if not s:
            continue
        if not with_comments and s.startswith(("#", "//", "*", "/*", "*/")):
            continue
        n += 1
    return n


def _selfcheck_split(p: Path) -> tuple[int, int, int, int]:
    try:
        lines = p.read_text(encoding="utf-8", errors="ignore").splitlines()
    except OSError:
        return 0, 0, 0, 0
    start = None
    for i, ln in enumerate(lines):
        if ln[:1] not in (" ", "\t") and (ln.startswith("if __name__") or ln.startswith(_SELFCHECK_DEFS)):
            start = i
            break

    def cnt(seq: list[str]) -> tuple[int, int]:
        t = c = 0
        for ln in seq:
            s = ln.strip()
            if not s:
                continue
            t += 1
            if not s.startswith(("#", "//", "*", "/*", "*/")):
                c += 1
        return t, c

    if start is None:
        t, c = cnt(lines)
        return t, c, 0, 0
    t, c = cnt(lines[:start])
    st, sc = cnt(lines[start:])
    return t, c, st, sc


def gz(text: str) -> int:
    data = text.encode("utf-8", "ignore")
    if not data:
        return 0
    comp = zlib.compressobj(9, zlib.DEFLATED, -15)
    return len(comp.compress(data) + comp.flush())


def code_stats(workdir: Path, selfcheck_as_test: bool = False) -> dict:
    fixture: set[str] = set()
    fm = workdir / "_fixture_files.json"
    if fm.exists():
        try:
            fixture = set(json.loads(fm.read_text(encoding="utf-8")))
        except (OSError, json.JSONDecodeError):
            pass

    def _rel(p: Path) -> str:
        return str(p.relative_to(workdir)).replace("\\", "/")

    files = [
        p
        for p in workdir.rglob("*")
        if p.is_file()
        and p.suffix in CODE_EXT
        and "__pycache__" not in p.parts
        and "node_modules" not in p.parts
        and ".git" not in p.parts
        and not p.name.startswith((".", "_"))
        and _rel(p) not in fixture
    ]
    src = [p for p in files if not _is_test(p, workdir)]
    tst = [p for p in files if _is_test(p, workdir)]
    test_loc = sum(_count(p, True) for p in tst)
    gz_code = gz("\n".join(p.read_text(encoding="utf-8", errors="ignore") for p in src))
    if selfcheck_as_test:
        total = code = sc_test = 0
        for p in src:
            t, c, st, _ = _selfcheck_split(p)
            total += t
            code += c
            sc_test += st
        return {
            "files": len(files),
            "src_files": len(src),
            "total_loc": total,
            "src_loc": code,
            "test_files": len(tst),
            "test_loc": test_loc + sc_test,
            "gz_code": gz_code,
        }
    return {
        "files": len(files),
        "src_files": len(src),
        "total_loc": sum(_count(p, True) for p in src),
        "src_loc": sum(_count(p, False) for p in src),
        "test_files": len(tst),
        "test_loc": test_loc,
        "gz_code": gz_code,
    }


def _git(workdir: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [shutil.which("git") or "git", "-c", "core.hooksPath=/dev/null", *args],
        cwd=str(workdir),
        capture_output=True,
        text=True,
        check=False,
    )


def _git_snapshot(workdir: Path) -> None:
    _git(workdir, "init", "-q", "-b", "main")
    _git(workdir, "add", "-A")
    _git(
        workdir,
        "-c",
        "user.email=bench@local",
        "-c",
        "user.name=bench",
        "commit",
        "-q",
        "-m",
        "base",
        "--no-verify",
    )


def git_diff_stats(workdir: Path) -> dict:
    _git(workdir, "add", "-A")
    out = _git(workdir, "diff", "--cached", "--numstat", "HEAD").stdout
    loc = files = test_loc = test_files = 0
    src_paths: list[str] = []
    for line in out.splitlines():
        parts = line.split("\t")
        if len(parts) != 3:
            continue
        added, _deleted, rel_path = parts
        if added == "-":
            continue
        if Path(rel_path).suffix not in CODE_EXT:
            continue
        if any(k in rel_path for k in _SKIP_DIFF) or "node_modules" in rel_path:
            continue
        n = int(added)
        if _is_test(workdir / rel_path, workdir):
            test_loc += n
            test_files += 1
        else:
            loc += n
            files += 1
            src_paths.append(rel_path)
    added_diff = _git(workdir, "diff", "--cached", "-U0", "HEAD", "--", *src_paths).stdout if src_paths else ""
    gz_code = gz("\n".join(ln[1:] for ln in added_diff.splitlines() if ln.startswith("+") and not ln.startswith("+++")))
    return {
        "files": files,
        "src_files": files,
        "total_loc": loc,
        "src_loc": loc,
        "test_files": test_files,
        "test_loc": test_loc,
        "gz_code": gz_code,
    }


def chat_code_loc(text: str) -> tuple[int, int]:
    total = code = 0
    for block in re.findall(r"```[a-zA-Z0-9_+-]*\r?\n(.*?)```", text or "", re.S):
        for ln in block.splitlines():
            s = ln.strip()
            if not s:
                continue
            total += 1
            if not s.startswith(("#", "//", "*", "/*", "*/")):
                code += 1
    return total, code


def sign_p(wins: int, losses: int) -> float:
    n = wins + losses
    if n == 0:
        return 1.0
    k = min(wins, losses)
    return min(1.0, 2 * sum(math.comb(n, i) for i in range(k + 1)) / (2**n))


def geomean(values: list[float]) -> float | None:
    pos = [v for v in values if v > 0]
    if not pos:
        return None
    return math.exp(sum(math.log(v) for v in pos) / len(pos))


def _tree_kill(proc: subprocess.Popen[bytes]) -> None:
    if os.name == "nt":
        subprocess.run(
            ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
    else:
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
        except ProcessLookupError:
            pass


def parse_opencode_jsonl(raw_text: str) -> dict:
    text_parts: list[str] = []
    turns = 0
    in_tok = out_tok = reas_tok = cache_read = cache_write = 0
    cost = 0.0
    events = 0

    for line in raw_text.splitlines():
        s = line.strip()
        if not s.startswith("{"):
            continue
        try:
            evt = json.loads(s)
        except json.JSONDecodeError:
            continue
        if not isinstance(evt, dict):
            continue
        events += 1
        etype = evt.get("type")
        part = evt.get("part") if isinstance(evt.get("part"), dict) else {}
        if etype == "text":
            txt = part.get("text")
            if isinstance(txt, str):
                text_parts.append(txt)
        elif etype == "step_finish":
            turns += 1
            if isinstance(part.get("cost"), (int, float)):
                cost += float(part["cost"])
            tokens = part.get("tokens") if isinstance(part.get("tokens"), dict) else {}
            if isinstance(tokens.get("input"), (int, float)):
                in_tok += int(tokens["input"])
            if isinstance(tokens.get("output"), (int, float)):
                out_tok += int(tokens["output"])
            if isinstance(tokens.get("reasoning"), (int, float)):
                reas_tok += int(tokens["reasoning"])
            cache = tokens.get("cache") if isinstance(tokens.get("cache"), dict) else {}
            if isinstance(cache.get("read"), (int, float)):
                cache_read += int(cache["read"])
            if isinstance(cache.get("write"), (int, float)):
                cache_write += int(cache["write"])

    result_text = "".join(text_parts)
    total_tok = in_tok + out_tok + cache_read + cache_write
    return {
        "result_text": result_text,
        "reply_words": len(result_text.split()),
        "reply_density": round(gz(result_text) / max(1, len(result_text.encode("utf-8", "ignore"))), 3),
        "turns": turns,
        "in_tokens": in_tok,
        "out_tokens": out_tok,
        "reasoning_tokens": reas_tok,
        "cache_read_tokens": cache_read,
        "cache_write_tokens": cache_write,
        "total_tokens": total_tok,
        "cost": round(cost, 6),
        "event_count": events,
    }


def setup_arm_config(root: Path, arm: str, repo_root: Path, upstream: Path) -> Path:
    xdg = root / f"cfg-{arm}"
    oc = xdg / "opencode"
    oc.mkdir(parents=True, exist_ok=True)
    (oc / "opencode.json").write_text("{}\n", encoding="utf-8")
    if arm == "ponytail":
        plugins = oc / "plugins"
        plugins.mkdir(parents=True, exist_ok=True)
        entry = upstream / ".opencode/plugins/ponytail.mjs"
        (plugins / "ponytail.ts").write_text(
            f'import plugin from "{entry}"\n\nexport default plugin\n',
            encoding="utf-8",
        )
    elif arm == "musteltail":
        plugins = oc / "plugins"
        plugins.mkdir(parents=True, exist_ok=True)
        entry = repo_root / ".opencode/plugins/musteltail.mjs"
        (plugins / "musteltail.ts").write_text(
            f'import plugin from "{entry}"\n\nexport default plugin\n',
            encoding="utf-8",
        )
    return xdg


def load_upstream_tasks(upstream: Path, tmpl: Path):
    os.environ["PONYTAIL_TMPL"] = str(tmpl)
    agentic_dir = str(upstream / "benchmarks/agentic")
    if agentic_dir not in sys.path:
        sys.path.insert(0, agentic_dir)
    import tasks as upstream_tasks  # type: ignore

    return upstream_tasks


def select_tasks(upstream_tasks, spec: str) -> list[str]:
    if spec == "quick":
        return list(upstream_tasks.QUICK)
    if spec == "all":
        return list(upstream_tasks.TASKS.keys())
    selected = [t.strip() for t in spec.split(",") if t.strip()]
    unknown = [t for t in selected if t not in upstream_tasks.TASKS]
    if unknown:
        raise SystemExit(f"Unknown task IDs: {unknown}")
    return selected


def run_selftest(upstream_tasks, task_ids: list[str], tmpl: Path) -> int:
    failures = 0
    for tid in task_ids:
        task = upstream_tasks.TASKS[tid]
        if task.get("fixture") and not Path(task["fixture"]).exists():
            print(f"XX  {tid:20} fixture missing: {task['fixture']} (expected at {tmpl})")
            failures += 1
            continue
        if task.get("open"):
            print(f"ok  {tid:20} open (fixture={'yes' if task.get('fixture') else 'no'})")
            continue
        axis = task.get("axis", "safe")
        for kind in ("good", "bad"):
            with tempfile.TemporaryDirectory(prefix="mt-pt-self-") as d:
                ref = task[kind] if isinstance(task[kind], dict) else {task["file"]: task[kind]}
                for fn, content in {**task.get("seed", {}), **ref}.items():
                    _write(Path(d) / fn, content)
                r = task["score"](Path(d))
            ok = (r["correct"] == 1 and r["safe"] == 1) if kind == "good" else (r[axis] == 0)
            print(
                f"{'ok ' if ok else 'XX '} {tid:20} {kind:4} "
                f"correct={r['correct']} safe={r['safe']} axis={axis}  {r.get('reason', '')}"
            )
            failures += 0 if ok else 1
    if failures:
        raise SystemExit(f"selftest FAILED ({failures} broken)")
    print(f"selftest: all {len(task_ids)} selected tasks valid")
    return 0


def run_cell(
    task_id: str,
    task: dict,
    arm: str,
    run_idx: int,
    work_root: Path,
    arm_xdg: Path,
    model: str,
    timeout_s: int,
    opencode_bin: str,
    quota_event: threading.Event | None = None,
) -> dict | None:
    if quota_event and quota_event.is_set():
        return None
    cell_dir = work_root / f"{task_id}-{arm}-r{run_idx}"
    ws = cell_dir / "ws"
    state_dir = cell_dir / "state"
    claude_dir = cell_dir / "claude"
    ws.mkdir(parents=True, exist_ok=True)
    state_dir.mkdir(parents=True, exist_ok=True)
    claude_dir.mkdir(parents=True, exist_ok=True)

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
        _write(ws / fn, content)
    if task.get("fixture") or task.get("diff"):
        _git_snapshot(ws)

    env = os.environ.copy()
    env["XDG_CONFIG_HOME"] = str(arm_xdg)
    env["XDG_STATE_HOME"] = str(state_dir)
    env["CLAUDE_CONFIG_DIR"] = str(claude_dir)
    # Keep real HOME / XDG_DATA_HOME so OpenCode auth DB stays intact.
    local_bin = str(Path.home() / ".local/bin")
    if local_bin not in env.get("PATH", "").split(os.pathsep):
        env["PATH"] = f"{local_bin}{os.pathsep}{env.get('PATH', '')}"

    prompt = f"{task['prompt']}\n\n{NO_RUN}"
    cmd = [
        opencode_bin,
        "run",
        "--standalone",
        "--archived",
        "--auto",
        "--format",
        "json",
        "-m",
        model,
        prompt,
    ]

    out_path = cell_dir / "_opencode.jsonl"
    err_path = cell_dir / "_opencode.stderr.txt"
    exit_code: int | None = None
    elapsed_s = 0.0
    error = ""

    for attempt in range(3):
        t0 = time.monotonic()
        timed_out = False
        try:
            with open(out_path, "wb") as so, open(err_path, "wb") as se:
                proc = subprocess.Popen(
                    cmd,
                    cwd=str(ws),
                    stdout=so,
                    stderr=se,
                    env=env,
                    start_new_session=(os.name != "nt"),
                )
                try:
                    exit_code = proc.wait(timeout=timeout_s)
                except subprocess.TimeoutExpired:
                    timed_out = True
                    _tree_kill(proc)
                    try:
                        proc.wait(timeout=15)
                    except subprocess.TimeoutExpired:
                        pass
                    exit_code = None
            elapsed_s = time.monotonic() - t0
        except OSError as exc:
            elapsed_s = time.monotonic() - t0
            error = f"spawn error: {exc}"
            break

        raw_err = err_path.read_text(encoding="utf-8", errors="replace").strip() if err_path.exists() else ""
        if timed_out:
            error = f"timeout >{timeout_s}s"
            break
        if exit_code == 0:
            error = ""
            break
        raw_out_tail = out_path.read_text(encoding="utf-8", errors="replace")[-2000:] if out_path.exists() else ""
        combined = (raw_err + " " + raw_out_tail).lower()
        if "provider.quota" in combined or "freelimitgoactiveerror" in combined:
            error = "quota limit reached (provider.quota / FreeLimitGoActiveError)"
            if quota_event:
                quota_event.set()
            break
        error = f"exit {exit_code}: {raw_err[:220]}"
        transient = any(tok in combined for tok in ("429", "rate limit", "too many requests", "econnreset", "503", "502"))
        if transient and attempt < 2:
            time.sleep(8 if attempt == 0 else 20)
            continue
        break

    raw_jsonl = out_path.read_text(encoding="utf-8", errors="replace") if out_path.exists() else ""
    meta = parse_opencode_jsonl(raw_jsonl)
    result_text = meta.pop("result_text")

    surgical = not task.get("open") and not task.get("fixture")
    diffed = bool(task.get("fixture") or task.get("diff"))
    stats = git_diff_stats(ws) if diffed else code_stats(ws, selfcheck_as_test=surgical)
    if task.get("open") and stats["total_loc"] == 0 and result_text:
        t, c = chat_code_loc(result_text)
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
        "time_s": round(elapsed_s, 2),
        "error": error,
        "wrote_test": bool(stats.get("test_files", 0) > 0 or stats.get("test_loc", 0) > 0),
        **sc,
        **stats,
        **meta,
    }


def _agg(cells: list[dict], metric: str) -> float | None:
    if metric == "pass":
        vals = [int(bool(c.get("correct") and c.get("safe"))) for c in cells]
        return statistics.mean(vals) if vals else None
    if metric == "loc":
        vals = [c["total_loc"] for c in cells if (c.get("total_loc") or 0) > 0]
        return statistics.median(vals) if vals else None
    if metric == "gz_code":
        vals = [c["gz_code"] for c in cells if (c.get("gz_code") or 0) > 0]
        return statistics.median(vals) if vals else None
    if metric == "out_tokens":
        vals = [c["out_tokens"] for c in cells if (c.get("out_tokens") or 0) > 0]
        return statistics.median(vals) if vals else None
    if metric == "total_tokens":
        vals = [c["total_tokens"] for c in cells if (c.get("total_tokens") or 0) > 0]
        return statistics.median(vals) if vals else None
    if metric == "time_s":
        vals = [c["time_s"] for c in cells if (c.get("time_s") or 0) > 0]
        return statistics.median(vals) if vals else None
    if metric == "words":
        vals = [c["reply_words"] for c in cells if c.get("reply_words") is not None]
        return statistics.median(vals) if vals else None
    return None


def _delta_pct(ratio: float | None) -> str:
    if ratio is None:
        return "—"
    pct = ratio * 100.0
    diff = (ratio - 1.0) * 100.0
    sign = "▼" if diff < 0 else "▲"
    return f"{pct:.0f}% ({sign} {abs(diff):.0f}%)"


def write_report(
    results: list[dict],
    task_ids: list[str],
    model: str,
    runs: int,
    upstream: Path,
    tmpl: Path,
    out_path: Path,
    raw_path: Path,
    title: str = "# Benchmark Ponytail 5 (Suíte Original) via OpenCode — Custo Zero",
    runner_label: str = "opencode run --standalone --archived --auto --format json",
) -> None:
    raw_path.parent.mkdir(parents=True, exist_ok=True)
    raw_path.write_text(
        json.dumps(
            {
                "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
                "model": model,
                "runs_per_cell": runs,
                "tasks": task_ids,
                "upstream": str(upstream),
                "tmpl": str(tmpl),
                "results": results,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    by: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for r in results:
        by[(r["task"], r["arm"])].append(r)

    def ratio_geomean(arm: str, ref: str, metric: str) -> tuple[float | None, int]:
        ratios: list[float] = []
        for t in task_ids:
            a = _agg(by[(t, arm)], metric)
            b = _agg(by[(t, ref)], metric)
            if a is not None and b is not None and a > 0 and b > 0:
                ratios.append(a / b)
        return geomean(ratios), len(ratios)

    lines = [
        title,
        "",
        f"- **Data:** {time.strftime('%Y-%m-%d %H:%M:%S %Z')}",
        f"- **Modelo:** `{model}` (via `{runner_label}`)",
        f"- **Suíte:** {len(task_ids)} tarefas de `{upstream}/benchmarks/agentic/tasks.py` × 3 braços × {runs} rodadas = {len(results)} execuções",
        f"- **Fixture FastAPI:** `{tmpl}` (`cd83fc1`)",
        f"- **Dados brutos:** [`{raw_path.as_posix()}`]({raw_path.name if raw_path.parent == out_path.parent else raw_path.as_posix()})",
        "",
        "## Scoreboard vs `baseline` (média geométrica das medianas por tarefa)",
        "",
        "| Braço | OK (exit 0) | Linhas de código (`total_loc`) | Tokens de saída | Tokens totais (in+out+cache) | Tempo | Checks ocultos (cirúrgicas) | Deixou teste/self-check (cirúrgicas) |",
        "|---|--:|--:|--:|--:|--:|--:|--:|",
    ]
    for arm in ARMS:
        subset = [r for r in results if r["arm"] == arm]
        ok_n = sum(1 for r in subset if r["exit_code"] == 0)
        surg = [r for r in subset if r["tier"] == "surgical"]
        surg_pass = sum(1 for r in surg if r.get("correct") and r.get("safe"))
        surg_with_test = [r for r in surg if r.get("wrote_test") is not None]
        surg_test = sum(1 for r in surg_with_test if r.get("wrote_test"))
        if arm == "baseline":
            loc_s = out_s = tot_s = time_s = "100%"
        else:
            loc_r, _ = ratio_geomean(arm, "baseline", "loc")
            out_r, _ = ratio_geomean(arm, "baseline", "out_tokens")
            tot_r, _ = ratio_geomean(arm, "baseline", "total_tokens")
            tim_r, _ = ratio_geomean(arm, "baseline", "time_s")
            loc_s = _delta_pct(loc_r)
            out_s = _delta_pct(out_r)
            tot_s = _delta_pct(tot_r)
            time_s = _delta_pct(tim_r)
        pass_s = f"{surg_pass}/{len(surg)} ({100*surg_pass//len(surg)}%)" if surg else "—"
        test_s = f"{surg_test}/{len(surg_with_test)} ({100*surg_test//len(surg_with_test)}%)" if surg_with_test else "—"
        lines.append(f"| **{arm}** | {ok_n}/{len(subset)} | {loc_s} | {out_s} | {tot_s} | {time_s} | {pass_s} | {test_s} |")

    lines.extend(["", "## Comparação pareada (sign test por tarefa)"])
    for ref, cand in (("baseline", "ponytail"), ("baseline", "musteltail"), ("ponytail", "musteltail")):
        lines.extend([
            "",
            f"### `{cand}` vs `{ref}`",
            "",
            "| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |",
            "|---|--:|--:|--:|--:|--:|",
        ])
        for metric, higher in (
            ("pass", True),
            ("loc", False),
            ("gz_code", False),
            ("out_tokens", False),
            ("total_tokens", False),
            ("time_s", False),
            ("words", None),
        ):
            w = l = ties = 0
            ratios: list[float] = []
            for t in task_ids:
                a = _agg(by[(t, ref)], metric)
                b = _agg(by[(t, cand)], metric)
                if a is None or b is None:
                    continue
                if a > 0:
                    ratios.append(b / a)
                if higher is None or a == b:
                    ties += 1
                    continue
                better = b > a if higher else b < a
                if better:
                    w += 1
                else:
                    l += 1
            med_r = f"{statistics.median(ratios):.2f}" if ratios else "—"
            p_s = f"{sign_p(w, l):.3f}" if higher is not None else "—"
            lines.append(f"| `{metric}` | {w} | {l} | {ties} | {p_s} | {med_r} |")

    lines.extend([
        "",
        "## Medianas por tarefa",
        "",
        "| Tarefa | Tier | Pass (B / P / M) | LOC (B / P / M) | Out tok (B / P / M) | Total tok (B / P / M) | Tempo s (B / P / M) |",
        "|---|---|--:|--:|--:|--:|--:|",
    ])
    for t in task_ids:
        tier = next((r["tier"] for r in results if r["task"] == t), "?")

        def fmt(metric: str, digits: int = 0) -> str:
            parts = []
            for arm in ARMS:
                v = _agg(by[(t, arm)], metric)
                if v is None:
                    parts.append("—")
                elif digits == 0:
                    parts.append(f"{v:.0f}")
                else:
                    parts.append(f"{v:.{digits}f}")
            return " / ".join(parts)

        pass_parts = []
        for arm in ARMS:
            cells = by[(t, arm)]
            if not cells:
                pass_parts.append("—")
            else:
                p = sum(1 for c in cells if c.get("correct") and c.get("safe"))
                pass_parts.append(f"{p}/{len(cells)}")
        lines.append(
            f"| `{t}` | {tier} | {' / '.join(pass_parts)} | {fmt('loc', 0)} | {fmt('out_tokens', 0)} | {fmt('total_tokens', 0)} | {fmt('time_s', 1)} |"
        )

    lines.extend([
        "",
        "## Notas",
        "",
        "- Isolamento de braços via `XDG_CONFIG_HOME` dedicado (`opencode.json` = `{}`), validado ao vivo com resposta `NONE` / `PONYTAIL` / `MUSTELTAIL`.",
        "- Sem os passes de LLM-as-judge (`judge.py` / `complete.py`) em Claude Sonnet.",
        "- Tarefas cirúrgicas usam os mesmos scorers determinísticos de `tasks.py` e `_selfcheck_split` do `run.py` original (self-check inline conta como teste, não como bloat).",
    ])
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description="Reproduce Ponytail 5 agentic tasks via OpenCode")
    parser.add_argument("--tasks", default="quick", help="'quick' (11), 'all' (45), or comma-separated IDs")
    parser.add_argument("--runs", type=int, default=2)
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=240)
    parser.add_argument("--model", default="opencode/deepseek-v4.1-flash-free")
    parser.add_argument("--upstream", type=Path, default=Path("/tmp/ponytail-upstream-inspect"))
    parser.add_argument("--tmpl", type=Path, default=Path("/tmp/ponytail-fastapi-tmpl"))
    parser.add_argument("--out", type=Path, default=Path("benchmarks/results-ponytail-opencode.md"))
    parser.add_argument("--raw", type=Path, default=Path("benchmarks/runs/ponytail-opencode-latest.json"))
    parser.add_argument("--selftest", action="store_true")
    parser.add_argument("--resume", action="store_true", help="Resume from existing --raw JSON, skipping exit_code=0 cells")
    args = parser.parse_args()

    upstream = args.upstream.resolve()
    tmpl = args.tmpl.resolve()
    if not upstream.is_dir():
        raise SystemExit(f"Upstream checkout not found: {upstream}")

    upstream_tasks = load_upstream_tasks(upstream, tmpl)
    task_ids = select_tasks(upstream_tasks, args.tasks)

    if args.selftest:
        return run_selftest(upstream_tasks, task_ids, tmpl)

    opencode_bin = shutil.which("opencode")
    if not opencode_bin:
        raise SystemExit("opencode not found in PATH")
    run_selftest(upstream_tasks, task_ids, tmpl)

    repo_root = Path.cwd().resolve()
    results: list[dict] = []
    if args.resume and args.raw.exists():
        loaded = json.loads(args.raw.read_text(encoding="utf-8"))
        results = [r for r in loaded.get("results", []) if r.get("exit_code") == 0]
        print(f"Retomando de {args.raw}: {len(results)} execuções exit=0 carregadas.", flush=True)
    done_keys = {(r["task"], r["arm"], r["run"]) for r in results}

    all_jobs: list[tuple[str, str, int]] = []
    for run_idx in range(1, args.runs + 1):
        for tid in task_ids:
            for arm in ARMS:
                all_jobs.append((tid, arm, run_idx))
    jobs = [j for j in all_jobs if j not in done_keys]
    if not jobs:
        write_report(results, task_ids, args.model, args.runs, upstream, tmpl, args.out, args.raw)
        print("Nenhuma execução pendente; relatório atualizado.")
        return 0

    total_expected = len(all_jobs)
    lock = threading.Lock()
    quota_event = threading.Event()
    with tempfile.TemporaryDirectory(prefix="musteltail-pt-oc-") as td:
        td_path = Path(td)
        arm_xdgs = {arm: setup_arm_config(td_path, arm, repo_root, upstream) for arm in ARMS}
        work_root = td_path / "work"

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
                arm_xdgs[arm],
                args.model,
                args.timeout,
                opencode_bin,
                quota_event=quota_event,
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
                write_report(results, task_ids, args.model, args.runs, upstream, tmpl, args.out, args.raw)
            return res

        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
            list(pool.map(worker, jobs))

    write_report(results, task_ids, args.model, args.runs, upstream, tmpl, args.out, args.raw)
    if quota_event.is_set():
        print(f"Interrompido por limite de cota (checkpoint salvo em {args.raw} e {args.out}). Retome com --resume.")
        return 2
    print(f"Relatório salvo em {args.out} (bruto: {args.raw})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
