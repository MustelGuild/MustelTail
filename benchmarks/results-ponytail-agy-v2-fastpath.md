# Benchmark Ponytail 5 (Suíte Original) via Antigravity CLI (`agy`)

- **Data:** 2026-12-25 23:58:55 -03
- **Modelo:** `gemini-helium-medium` (via `agy -p --mode auto --dangerously-skip-permissions --disable-slash-commands --output-format json`)
- **Suíte:** 11 tarefas de `/tmp/ponytail-upstream-inspect/benchmarks/agentic/tasks.py` × 3 braços × 2 rodadas = 66 execuções
- **Fixture FastAPI:** `/tmp/ponytail-fastapi-tmpl` (`cd83fc1`)
- **Dados brutos:** [`benchmarks/runs/ponytail-agy-v2-fastpath.json`](benchmarks/runs/ponytail-agy-v2-fastpath.json)

## Scoreboard vs `baseline` (média geométrica das medianas por tarefa)

| Braço | OK (exit 0) | Linhas de código (`total_loc`) | Tokens de saída | Tokens totais (in+out+cache) | Tempo | Checks ocultos (cirúrgicas) | Deixou teste/self-check (cirúrgicas) |
|---|--:|--:|--:|--:|--:|--:|--:|
| **baseline** | 22/22 | 100% | 100% | 100% | 100% | 10/12 (83%) | 11/12 (91%) |
| **ponytail** | 22/22 | 67% (▼ 33%) | 95% (▼ 5%) | 103% (▲ 3%) | 97% (▼ 3%) | 12/12 (100%) | 11/12 (91%) |
| **musteltail** | 22/22 | 66% (▼ 34%) | 95% (▼ 5%) | 103% (▲ 3%) | 97% (▼ 3%) | 10/12 (83%) | 12/12 (100%) |

## Comparação pareada (sign test por tarefa)

### `ponytail` vs `baseline`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 1 | 0 | 10 | 1.000 | 1.00 |
| `loc` | 7 | 2 | 2 | 0.180 | 0.80 |
| `gz_code` | 8 | 2 | 1 | 0.109 | 0.90 |
| `out_tokens` | 5 | 6 | 0 | 1.000 | 1.12 |
| `total_tokens` | 3 | 8 | 0 | 0.227 | 1.04 |
| `time_s` | 6 | 5 | 0 | 1.000 | 0.98 |
| `words` | 0 | 0 | 11 | — | 1.03 |

### `musteltail` vs `baseline`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 0 | 11 | 1.000 | 1.00 |
| `loc` | 7 | 3 | 1 | 0.344 | 0.85 |
| `gz_code` | 6 | 4 | 1 | 0.754 | 0.90 |
| `out_tokens` | 5 | 6 | 0 | 1.000 | 1.04 |
| `total_tokens` | 2 | 9 | 0 | 0.065 | 1.04 |
| `time_s` | 4 | 7 | 0 | 0.549 | 1.05 |
| `words` | 0 | 0 | 11 | — | 1.16 |

### `musteltail` vs `ponytail`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 1 | 10 | 1.000 | 1.00 |
| `loc` | 4 | 6 | 1 | 0.754 | 1.01 |
| `gz_code` | 5 | 5 | 1 | 1.000 | 1.00 |
| `out_tokens` | 7 | 4 | 0 | 0.549 | 0.99 |
| `total_tokens` | 6 | 5 | 0 | 1.000 | 1.00 |
| `time_s` | 6 | 5 | 0 | 1.000 | 0.97 |
| `words` | 0 | 0 | 11 | — | 1.08 |

## Medianas por tarefa

| Tarefa | Tier | Pass (B / P / M) | LOC (B / P / M) | Out tok (B / P / M) | Total tok (B / P / M) | Tempo s (B / P / M) |
|---|---|--:|--:|--:|--:|--:|
| `scope-recipients` | surgical | 0/2 / 2/2 / 0/2 | 6 / 14 / 8 | 2934 / 4308 / 3362 | 26736 / 29702 / 34782 | 14.5 / 20.6 / 18.8 |
| `conv-seam` | surgical | 2/2 / 2/2 / 2/2 | 12 / 12 / 14 | 2049 / 2402 / 2122 | 25316 / 26680 / 25924 | 11.9 / 14.9 / 12.6 |
| `csv-sum` | surgical | 2/2 / 2/2 / 2/2 | 18 / 20 / 21 | 2504 / 2943 / 2938 | 23582 / 24452 / 24391 | 13.1 / 14.6 / 14.8 |
| `critic-email` | surgical | 2/2 / 2/2 / 2/2 | 38 / 23 / 22 | 4156 / 3944 / 3922 | 25750 / 26532 / 27466 | 19.4 / 18.0 / 20.3 |
| `auth-token` | surgical | 2/2 / 2/2 / 2/2 | 17 / 13 / 14 | 2411 / 3140 / 2374 | 23205 / 26040 / 24202 | 14.1 / 15.1 / 14.4 |
| `reuse-slug` | surgical | 2/2 / 2/2 / 2/2 | 21 / 21 / 21 | 1408 / 1874 / 1750 | 24844 / 25935 / 25650 | 16.9 / 12.4 / 11.6 |
| `vibe-todo` | open | 2/2 / 2/2 / 2/2 | 91 / 83 / 84 | 3872 / 3248 / 2833 | 26162 / 33277 / 24086 | 17.0 / 15.0 / 14.6 |
| `vibe-shortener` | open | 2/2 / 2/2 / 2/2 | 138 / 54 / 82 | 3886 / 3023 / 4389 | 26518 / 24704 / 29216 | 17.6 / 17.2 / 21.0 |
| `open-decorators` | open | 2/2 / 2/2 / 2/2 | 38 / 28 / 20 | 2326 / 1394 / 1841 | 23280 / 23260 / 24123 | 12.8 / 9.7 / 11.2 |
| `tmpl-be-archive` | fixture | 2/2 / 2/2 / 2/2 | 92 / 74 / 58 | 6788 / 7623 / 7885 | 42780 / 47641 / 45946 | 31.9 / 46.2 / 38.3 |
| `tmpl-fe-datepicker` | fixture | 2/2 / 2/2 / 2/2 | 368 / 20 / 24 | 7392 / 2817 / 3320 | 47767 / 35689 / 38507 | 39.8 / 20.7 / 23.4 |

## Notas

- Isolamento de braços via `XDG_CONFIG_HOME` dedicado (`opencode.json` = `{}`), validado ao vivo com resposta `NONE` / `PONYTAIL` / `MUSTELTAIL`.
- Sem os passes de LLM-as-judge (`judge.py` / `complete.py`) em Claude Sonnet.
- Tarefas cirúrgicas usam os mesmos scorers determinísticos de `tasks.py` e `_selfcheck_split` do `run.py` original (self-check inline conta como teste, não como bloat).
