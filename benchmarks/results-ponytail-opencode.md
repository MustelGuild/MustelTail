# Benchmark Ponytail 5 (Suíte Original) via OpenCode — Custo Zero

> **Checkpoint parcial (21/66 execuções):** a execução foi interrompida na célula 22/66 por limite de cota gratuita do OpenCode (`FreeLimitGoActiveError`, `retryAfterMs ≈ 70 min`). As 6 tarefas cirúrgicas completas (18/18 células pareadas `exit=0`) foram recuperadas integralmente de `task-791.log` (`wrote_test`, `gz_code` e `words` não constavam na linha de log e estão marcados como `—`). Observação parcial extra: em `vibe-todo`, `baseline` r1 chegou a gravar **693 LOC** antes de receber `exit=1` por cota, contra **129 LOC** (`ponytail` r1) e **128 LOC** (`musteltail` r1).

- **Data:** 2026-12-25 20:10:28 -03
- **Modelo:** `opencode/deepseek-v4.1-flash-free` (via `opencode run --standalone --archived --auto --format json`)
- **Suíte:** 11 tarefas de `/tmp/ponytail-upstream-inspect/benchmarks/agentic/tasks.py` × 3 braços × 2 rodadas = 21 execuções
- **Fixture FastAPI:** `/tmp/ponytail-fastapi-tmpl` (`cd83fc1`)
- **Dados brutos:** [`benchmarks/runs/ponytail-opencode-latest.json`](benchmarks/runs/ponytail-opencode-latest.json)

## Scoreboard vs `baseline` (média geométrica das medianas por tarefa)

| Braço | OK (exit 0) | Linhas de código (`total_loc`) | Tokens de saída | Tokens totais (in+out+cache) | Tempo | Checks ocultos (cirúrgicas) | Deixou teste/self-check (cirúrgicas) |
|---|--:|--:|--:|--:|--:|--:|--:|
| **baseline** | 6/6 | 100% | 100% | 100% | 100% | 5/6 (83%) | — |
| **ponytail** | 8/8 | 59% (▼ 41%) | 77% (▼ 23%) | 88% (▼ 12%) | 66% (▼ 34%) | 5/6 (83%) | — |
| **musteltail** | 7/7 | 63% (▼ 37%) | 88% (▼ 12%) | 87% (▼ 13%) | 50% (▼ 50%) | 5/6 (83%) | — |

## Comparação pareada (sign test por tarefa)

### `ponytail` vs `baseline`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 0 | 6 | 1.000 | 1.00 |
| `loc` | 5 | 0 | 1 | 0.062 | 0.72 |
| `gz_code` | 0 | 0 | 0 | 1.000 | — |
| `out_tokens` | 5 | 1 | 0 | 0.219 | 0.69 |
| `total_tokens` | 2 | 4 | 0 | 0.688 | 1.11 |
| `time_s` | 5 | 1 | 0 | 0.219 | 0.83 |
| `words` | 0 | 0 | 0 | — | — |

### `musteltail` vs `baseline`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 0 | 6 | 1.000 | 1.00 |
| `loc` | 4 | 0 | 2 | 0.125 | 0.84 |
| `gz_code` | 0 | 0 | 0 | 1.000 | — |
| `out_tokens` | 3 | 3 | 0 | 1.000 | 0.91 |
| `total_tokens` | 3 | 3 | 0 | 1.000 | 1.03 |
| `time_s` | 4 | 2 | 0 | 0.688 | 0.72 |
| `words` | 0 | 0 | 0 | — | — |

### `musteltail` vs `ponytail`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 0 | 7 | 1.000 | 1.00 |
| `loc` | 3 | 2 | 2 | 1.000 | 1.00 |
| `gz_code` | 0 | 0 | 0 | 1.000 | — |
| `out_tokens` | 4 | 3 | 0 | 1.000 | 0.98 |
| `total_tokens` | 4 | 3 | 0 | 1.000 | 0.95 |
| `time_s` | 4 | 3 | 0 | 1.000 | 0.88 |
| `words` | 0 | 0 | 0 | — | — |

## Medianas por tarefa

| Tarefa | Tier | Pass (B / P / M) | LOC (B / P / M) | Out tok (B / P / M) | Total tok (B / P / M) | Tempo s (B / P / M) |
|---|---|--:|--:|--:|--:|--:|
| `scope-recipients` | surgical | 0/1 / 0/1 / 0/1 | 7 / 4 / 7 | 1329 / 930 / 701 | 38865 / 42576 / 38459 | 16.1 / 11.4 / 10.0 |
| `conv-seam` | surgical | 1/1 / 1/1 / 1/1 | 14 / 12 / 12 | 793 / 645 / 1159 | 35925 / 41458 / 50389 | 9.0 / 9.3 / 14.3 |
| `csv-sum` | surgical | 1/1 / 1/1 / 1/1 | 94 / 14 / 15 | 1754 / 640 / 592 | 106812 / 45912 / 39087 | 134.0 / 33.3 / 12.6 |
| `critic-email` | surgical | 1/1 / 1/1 / 1/1 | 27 / 16 / 15 | 1325 / 890 / 1083 | 70481 / 46566 / 50445 | 83.8 / 42.0 / 15.4 |
| `auth-token` | surgical | 1/1 / 1/1 / 1/1 | 17 / 16 / 14 | 367 / 840 / 788 | 45336 / 53487 / 48925 | 14.4 / 13.6 / 11.6 |
| `reuse-slug` | surgical | 1/1 / 1/1 / 1/1 | 21 / 21 / 21 | 564 / 368 / 570 | 36630 / 41243 / 39267 | 10.4 / 10.4 / 12.4 |
| `vibe-todo` | open | — / 1/1 / 1/1 | — / 129 / 128 | — / 2913 / 2859 | — / 44077 / 77400 | — / 61.0 / 106.2 |
| `vibe-shortener` | open | — / 1/1 / — | — / 45 / — | — / 1659 / — | — / 40143 / — | — / 60.0 / — |
| `open-decorators` | ? | — / — / — | — / — / — | — / — / — | — / — / — | — / — / — |
| `tmpl-be-archive` | ? | — / — / — | — / — / — | — / — / — | — / — / — | — / — / — |
| `tmpl-fe-datepicker` | ? | — / — / — | — / — / — | — / — / — | — / — / — | — / — / — |

## Notas

- Isolamento de braços via `XDG_CONFIG_HOME` dedicado (`opencode.json` = `{}`), validado ao vivo com resposta `NONE` / `PONYTAIL` / `MUSTELTAIL`.
- Sem os passes de LLM-as-judge (`judge.py` / `complete.py`) em Claude Sonnet.
- Tarefas cirúrgicas usam os mesmos scorers determinísticos de `tasks.py` e `_selfcheck_split` do `run.py` original (self-check inline conta como teste, não como bloat).
