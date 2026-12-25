"""Adaptador fino Hermes Agent para MustelTail (Python stdlib, delegando ao CLI Rust)."""

from __future__ import annotations

import json
import os
import re
import subprocess
from pathlib import Path
from typing import Any, Callable

DEFAULT_MODE = "full"
RUNTIME_MODES = {"off", "lite", "full", "ultra"}
SKILL_COMMANDS = {
    "musteltail-review": "Review the current diff or provided target: bugs, security, load, missing tests, speed, and what to cut.",
    "musteltail-audit": "Audit the whole repo: bugs, security, load, missing tests, speed, and what to cut.",
    "musteltail-debt": "List every deliberate `shortcut:` comment and its upgrade path.",
    "musteltail-gain": "Show the upstream Ponytail 5 measured-impact scoreboard.",
    "musteltail-help": "Show the MustelTail command reference.",
    "musteltail-task-to-pr": "Turn a task into a GitHub PR, then review and fix it until nothing is left.",
}

ROOT = Path(__file__).resolve().parent
SKILLS_DIR = ROOT / "skills"
AGENTS_MD = ROOT / "AGENTS.md"

_current_mode: str | None = None


def _normalize_runtime_mode(mode: str | None) -> str | None:
    if not isinstance(mode, str):
        return None
    normalized = mode.strip().lower()
    return normalized if normalized in RUNTIME_MODES else None


def _run_cli(args: list[str]) -> str | None:
    env = {**os.environ, "MUSTELTAIL_PLUGIN_ROOT": str(ROOT)}
    try:
        res = subprocess.run(
            ["musteltail", *args],
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=5,
            shell=False,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if res.returncode != 0:
        return None
    return res.stdout.strip()


def _config_dir() -> Path:
    if os.environ.get("XDG_CONFIG_HOME"):
        return Path(os.environ["XDG_CONFIG_HOME"]) / "musteltail"
    if os.name == "nt":
        return Path(os.environ.get("APPDATA", Path.home() / "AppData" / "Roaming")) / "musteltail"
    return Path.home() / ".config" / "musteltail"


def _default_mode() -> str:
    cli_mode = _normalize_runtime_mode(_run_cli(["mode-tracker", "--get-default"]))
    if cli_mode:
        return cli_mode
    env_mode = _normalize_runtime_mode(os.environ.get("MUSTELTAIL_DEFAULT_MODE"))
    if env_mode:
        return env_mode
    try:
        data = json.loads((_config_dir() / "config.json").read_text(encoding="utf-8-sig"))
        file_mode = _normalize_runtime_mode(data.get("defaultMode"))
        if file_mode:
            return file_mode
    except Exception:
        pass
    return DEFAULT_MODE


def _fallback_instructions(mode: str) -> str:
    try:
        return f"MUSTELTAIL MODE ACTIVE — level: {mode}\n\n{AGENTS_MD.read_text(encoding='utf-8')}"
    except OSError:
        return (
            f"MUSTELTAIL MODE ACTIVE — level: {mode}\n\n"
            "You are a lazy senior developer. Solve the whole problem with the least new code. "
            "Never cut trust-boundary validation, data-loss handling, security, accessibility, "
            "or anything the user asked for."
        )


def build_injected_context(mode: str | None = None) -> str:
    """Retorna o contexto MustelTail filtrado para o modo ativo via CLI Rust."""
    effective = _normalize_runtime_mode(mode) or _default_mode()
    if effective == "off":
        return ""
    cli_text = _run_cli(["activate", "--print-mode", effective])
    if cli_text:
        return cli_text
    return _fallback_instructions(effective)


def _pre_llm_call(
    session_id: str = "", conversation_history: Any = None, **_: Any
) -> dict[str, str] | None:
    mode = _current_mode or _default_mode()
    context = build_injected_context(mode) or "MUSTELTAIL MODE OFF"

    for message in reversed(conversation_history or []):
        if not isinstance(message, dict):
            continue
        api_content = message.get("api_content")
        if not isinstance(api_content, str):
            continue
        matches = re.findall(r"MUSTELTAIL MODE (?:ACTIVE — level: ([a-z]+)|OFF)", api_content)
        if matches:
            return None if (matches[-1] or "off") == mode else {"context": context}

    return None if mode == "off" else {"context": context}


def _skill_prompt(command: str, args: str = "") -> str:
    tail = args.strip()
    target = f"\n\nUser arguments: {tail}" if tail else ""
    return (
        f"Load and follow the Hermes plugin skill `musteltail:{command}`. "
        f"{SKILL_COMMANDS[command]}{target}"
    )


def _slash_access_denied(event: Any, gateway: Any, command: str) -> bool:
    if gateway is None or event is None:
        return False
    checker = getattr(gateway, "_check_slash_access", None)
    source = getattr(event, "source", None)
    if checker is None or source is None:
        return False
    try:
        return checker(source, command) is not None
    except Exception:
        return True


def rewrite_gateway_command(event: Any = None, gateway: Any = None, **_: Any) -> dict[str, str] | None:
    """Reescreve comandos /musteltail-* autorizados no gateway em prompts normais."""
    text = str(getattr(event, "text", "") or "").strip()
    if not text.startswith("/"):
        return None
    head, _, rest = text[1:].partition(" ")
    command = head.replace("_", "-").lower()
    if command not in SKILL_COMMANDS:
        return None
    if _slash_access_denied(event, gateway, command):
        return None
    return {"action": "rewrite", "text": _skill_prompt(command, rest)}


def _handle_mode_command(raw_args: str) -> str:
    global _current_mode
    arg = (raw_args or "").strip().lower()
    if not arg:
        mode = _current_mode or _default_mode()
        if mode != "off":
            return f"MustelTail mode: {mode}. Use `/musteltail lite|full|ultra|off`."
        default = _default_mode()
        _current_mode = "full" if default == "off" else default
        return f"MustelTail mode set to {_current_mode}."
    mode = _normalize_runtime_mode(arg)
    if not mode:
        return "Usage: /musteltail [lite|full|ultra|off]"
    _current_mode = mode
    return f"MustelTail mode set to {mode}."


def _make_skill_command_handler(ctx: Any, command: str) -> Callable[[str], str]:
    def handler(raw_args: str) -> str:
        prompt = _skill_prompt(command, raw_args or "")
        injected = False
        try:
            injected = bool(ctx.inject_message(prompt))
        except Exception:
            injected = False
        if injected:
            return f"Queued `{command}` for the agent."
        return prompt

    return handler


def register(ctx: Any) -> None:
    """Registra hooks, skills e comandos slash do MustelTail no Hermes Agent."""
    for child in sorted(SKILLS_DIR.iterdir() if SKILLS_DIR.exists() else []):
        skill_md = child / "SKILL.md"
        if child.is_dir() and skill_md.exists():
            ctx.register_skill(child.name, skill_md)

    ctx.register_hook("pre_llm_call", _pre_llm_call)
    ctx.register_hook("pre_gateway_dispatch", rewrite_gateway_command)

    ctx.register_command(
        "musteltail",
        _handle_mode_command,
        description="Set MustelTail lazy senior dev mode: lite, full, ultra, or off.",
        args_hint="[lite|full|ultra|off]",
    )
    for command, description in SKILL_COMMANDS.items():
        ctx.register_command(
            command,
            _make_skill_command_handler(ctx, command),
            description=description,
            args_hint="[target or notes]",
        )
