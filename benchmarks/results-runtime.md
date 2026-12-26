# Benchmark de Runtime — MustelTail (Rust) vs Ponytail (Node.js/Bash)

- **Data:** 2026-12-25 19:07:48 -03
- **Ambiente:** Linux (`x86_64`), `rustc 1.101.0 (4fe83d837 2026-12-22)`, Node.js `v26.7.0`
- **Repetições:** 50 execuções + 5 warmup por cenário (ReDoS: 5 execuções + 1 warmup, timeout 3 s)
- **Binário MustelTail:** `target/release/musteltail` (`3.37 MB`, standalone, sem runtime externo)
- **Upstream Ponytail:** `/tmp/ponytail-upstream-inspect` (`v5.4.0 + 4`, `hooks/` = `368.0 KB`, `scripts/` = `21.6 KB` + binário `node` = `141.0 MB`)

| Cenário | MustelTail p50 (ms) | MustelTail p95 (ms) | Ponytail p50 (ms) | Ponytail p95 (ms) | Speedup (p50) | MustelTail RSS (MB) | Ponytail RSS (MB) |
|---|--:|--:|--:|--:|--:|--:|--:|
| mode-tracker (no-op) | 1.24 | 1.80 | 24.92 | 28.67 | **20.0x** | 4.0 | 53.0 |
| mode-tracker (switch ultra) | 1.35 | 1.57 | 25.15 | 26.93 | **18.6x** | 4.0 | 53.1 |
| activate (MAP=0) | 1.77 | 1.98 | 25.72 | 27.99 | **14.5x** | 4.9 | 53.1 |
| activate (com map) | 10.90 | 11.55 | 61.86 | 66.54 | **5.7x** | 9.0 | 54.3 |
| map (codebase scan) | 10.22 | 10.97 | 30.78 | 34.76 | **3.0x** | 8.9 | 54.2 |
| subagent (matcher match) | 1.49 | 1.66 | 25.19 | 26.67 | **16.9x** | 4.9 | 53.0 |
| subagent (ReDoS (a+)+$) | 1.22 | 1.39 | 127.41 | 130.38 | **104.2x** | 4.7 | 53.3 |
| statusline (badge ultra) | 1.05 | 1.39 | 3.36 | 3.67 | **3.2x** | 3.9 | 3.5 |
| check-rule-copies | 1.29 | 1.66 | 18.94 | 20.34 | **14.7x** | 3.7 | 49.0 |
| check-versions | 1.64 | 1.77 | 18.25 | 19.70 | **11.1x** | 4.6 | 48.9 |

## Notas

- Cada execução rodou com `HOME`, `USERPROFILE`, `XDG_CONFIG_HOME` e `CLAUDE_CONFIG_DIR` isolados em pasta temporária.
- `activate (com map)` e `map (codebase scan)` escanearam o mesmo diretório (`MustelTail`) nos dois lados.
- No cenário `subagent (ReDoS (a+)+$)`, o Ponytail usa `vm.runInNewContext` com timeout interno (fail-open); o MustelTail usa a crate `regex` (autômato linear O(n)).
- `statusline` compara um processo Rust (`musteltail statusline`) contra `bash hooks/ponytail-statusline.sh` (que também faz fork de `head`, `tr`).
