---
name: musteltail-help
description: >
  Quick reference for MustelTail levels, skills and commands. One-shot display.
  Use for /musteltail-help, "musteltail help", "how do I use musteltail".
---

# MustelTail Help

Display this reference card when invoked. One-shot, do NOT change mode,
write flag files, or persist anything.

## Levels

| Level | Trigger | What changes |
|-------|---------|--------------|
| **Lite** | `/musteltail lite` | Build what was asked, name the smaller option in one line. |
| **Full** | `/musteltail` | The smallest complete change, a check where the logic needs one, and a reply that names what was skipped and any risk. Default. |
| **Ultra** | `/musteltail ultra` | Also questions the request and pushes back before building. |

Level sticks until changed or session end.

## Skills

| Skill | Trigger | What it does |
|-------|---------|--------------|
| **musteltail** | `/musteltail` | Lazy mode itself: least new code, clear replies that name skipped work and risks. |
| **musteltail-review** | `/musteltail-review` | Quality review of a diff: bugs, security, load, missing tests, speed, what to cut. Each finding says what goes wrong and how to fix it. |
| **musteltail-audit** | `/musteltail-audit` | The same quality review for the whole repo, ranked. |
| **musteltail-debt** | `/musteltail-debt` | Harvest `shortcut:` comments into a tracked ledger. |
| **musteltail-gain** | `/musteltail-gain` | Upstream Ponytail 5 measured-impact scoreboard: less code, less cost, more speed. |
| **musteltail-task-to-pr** | `/musteltail-task-to-pr` | A task in, a reviewed GitHub PR out: code, PR, then review rounds until nothing is left. Runs only when you call it. |
| **musteltail-help** | `/musteltail-help` | This card. |

In Codex CLI and the IDE extension, invoke skills with `$musteltail:musteltail`,
`$musteltail:musteltail-review`, or `$musteltail:musteltail-help`. Claude Code and
OpenCode use the slash-command forms above.

## Deactivate

Say "stop musteltail" or "normal mode". Resume anytime with `/musteltail`.
`/musteltail off` also works.

## Configure Default Mode

Default mode = `full`, auto-active every session. Change it:

**Environment variable** (highest priority):
```bash
export MUSTELTAIL_DEFAULT_MODE=ultra
```

**Config file** (`~/.config/musteltail/config.json`, Windows: `%APPDATA%\musteltail\config.json`):
```json
{ "defaultMode": "lite" }
```

Set `"off"` to disable auto-activation on session start, activate manually
with `/musteltail` when wanted.

Resolution: env var > config file > `full`.

## Credits

Based on [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) (MIT).
