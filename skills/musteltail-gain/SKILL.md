---
name: musteltail-gain
description: >
  Show measured savings (code, cost, speed) from the original Ponytail 5
  benchmark. One-shot display. Use for /musteltail-gain, "what does musteltail
  save", "musteltail impact".
---

# MustelTail Gain

Display this scoreboard when invoked. One-shot: do NOT change mode, write flag
files, or persist anything.

The figures below come from the published agentic benchmark of the original
[Ponytail 5](https://github.com/DietrichGebert/ponytail) ruleset: headless
Claude Code (Opus 5.5, default effort) on 39 tasks (feature tickets in a real
FastAPI + React repo, bug fixes, security and privacy cases, small apps), 5
runs each, against the same agent without the skill. 18 of the tasks have
hidden checks for correctness and safety. Each figure is the geometric mean of
the per-task medians. They are upstream benchmark averages, not measured on
MustelTail or the current repo.

## Scoreboard

Render plain ASCII bars. The bar length shows the ruleset as a share of the
no-skill baseline; the label carries the exact figure:

```
  musteltail gain         upstream Ponytail 5 benchmark · 39 tasks × 5 runs · Opus 5.5

  no-skill        ████████████████████  100%
  Lines of code   █████████···········   47%   ▼ 53%
  Output tokens   ███████████·········   55%   ▼ 45%
  Cost            ███████████████·····   74%   ▼ 26%
  Time            ████████████········   59%   ▼ 41%
  Hidden checks passed   97%  (no-skill 96%)
  Tests where the logic needs one   98%  (no-skill 68%)

  This repo:  /musteltail-debt  (shortcuts you deferred)
              /musteltail-audit (what's still cuttable)
```

## Honesty boundary

These are upstream benchmark averages, not this repo. NEVER print a per-repo
savings number ("you saved X lines/tokens here"): the unbuilt version was never
written, so there is no real baseline to subtract from in a live repo. The
only real per-repo figures come from `/musteltail-debt` (a counted ledger), and
this card points there instead of inventing one.

## Boundaries

One-shot display. Edits nothing, changes no mode.
