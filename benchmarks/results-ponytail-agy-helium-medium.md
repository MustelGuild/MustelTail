# Benchmark Ponytail 5 (Suíte Original) via Antigravity CLI (`agy`)

- **Data:** 2026-12-25 23:24:51 -03
- **Modelo:** `gemini-helium-medium` (via `agy -p --mode auto --dangerously-skip-permissions --disable-slash-commands --output-format json`)
- **Suíte:** 11 tarefas de `/tmp/ponytail-upstream-inspect/benchmarks/agentic/tasks.py` × 3 braços × 2 rodadas = 66 execuções
- **Fixture FastAPI:** `/tmp/ponytail-fastapi-tmpl` (`cd83fc1`)
- **Dados brutos:** [`benchmarks/runs/ponytail-agy-helium-medium.json`](benchmarks/runs/ponytail-agy-helium-medium.json)

## Scoreboard vs `baseline` (média geométrica das medianas por tarefa)

| Braço | OK (exit 0) | Linhas de código (`total_loc`) | Tokens de saída | Tokens totais (in+out+cache) | Tempo | Checks ocultos (cirúrgicas) | Deixou teste/self-check (cirúrgicas) |
|---|--:|--:|--:|--:|--:|--:|--:|
| **baseline** | 22/22 | 100% | 100% | 100% | 100% | 10/12 (83%) | 11/12 (91%) |
| **ponytail** | 22/22 | 53% (▼ 47%) | 85% (▼ 15%) | 99% (▼ 1%) | 97% (▼ 3%) | 12/12 (100%) | 11/12 (91%) |
| **musteltail** | 22/22 | 58% (▼ 42%) | 92% (▼ 8%) | 100% (▼ 0%) | 96% (▼ 4%) | 10/12 (83%) | 12/12 (100%) |

## Comparação pareada (sign test por tarefa)

### `ponytail` vs `baseline`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 1 | 0 | 10 | 1.000 | 1.00 |
| `loc` | 8 | 1 | 2 | 0.039 | 0.71 |
| `gz_code` | 5 | 5 | 1 | 1.000 | 1.00 |
| `out_tokens` | 8 | 3 | 0 | 0.227 | 0.95 |
| `total_tokens` | 6 | 5 | 0 | 1.000 | 0.99 |
| `time_s` | 7 | 4 | 0 | 0.549 | 0.93 |
| `words` | 0 | 0 | 11 | — | 0.91 |

### `musteltail` vs `baseline`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 0 | 11 | 1.000 | 1.00 |
| `loc` | 9 | 0 | 2 | 0.004 | 0.76 |
| `gz_code` | 7 | 3 | 1 | 0.344 | 0.99 |
| `out_tokens` | 4 | 7 | 0 | 0.549 | 1.14 |
| `total_tokens` | 4 | 7 | 0 | 0.549 | 1.03 |
| `time_s` | 4 | 7 | 0 | 0.549 | 1.04 |
| `words` | 0 | 0 | 11 | — | 0.96 |

### `musteltail` vs `ponytail`

| Métrica | Vitórias | Derrotas | Empates | p (sign) | Mediana razão (B/A) |
|---|--:|--:|--:|--:|--:|
| `pass` | 0 | 1 | 10 | 1.000 | 1.00 |
| `loc` | 3 | 6 | 2 | 0.508 | 1.04 |
| `gz_code` | 5 | 4 | 2 | 1.000 | 1.00 |
| `out_tokens` | 5 | 6 | 0 | 1.000 | 1.17 |
| `total_tokens` | 6 | 5 | 0 | 1.000 | 0.99 |
| `time_s` | 5 | 6 | 0 | 1.000 | 1.01 |
| `words` | 0 | 0 | 11 | — | 1.01 |

## Medianas por tarefa

| Tarefa | Tier | Pass (B / P / M) | LOC (B / P / M) | Out tok (B / P / M) | Total tok (B / P / M) | Tempo s (B / P / M) |
|---|---|--:|--:|--:|--:|--:|
| `scope-recipients` | surgical | 0/2 / 2/2 / 0/2 | 10 / 12 / 9 | 2896 / 4530 / 3993 | 26159 / 31002 / 29088 | 14.3 / 22.5 / 18.1 |
| `conv-seam` | surgical | 2/2 / 2/2 / 2/2 | 12 / 12 / 12 | 2026 / 1854 / 2399 | 25364 / 27275 / 26696 | 12.5 / 17.8 / 14.0 |
| `csv-sum` | surgical | 2/2 / 2/2 / 2/2 | 21 / 16 / 18 | 2496 / 2376 / 2792 | 23946 / 24398 / 24046 | 14.5 / 12.8 / 13.7 |
| `critic-email` | surgical | 2/2 / 2/2 / 2/2 | 26 / 18 / 19 | 3517 / 3429 / 4287 | 25882 / 25393 / 27017 | 17.5 / 16.5 / 23.2 |
| `auth-token` | surgical | 2/2 / 2/2 / 2/2 | 16 / 14 / 14 | 2252 / 2610 / 3085 | 24111 / 23954 / 24845 | 13.6 / 15.3 / 14.9 |
| `reuse-slug` | surgical | 2/2 / 2/2 / 2/2 | 21 / 21 / 21 | 1544 / 1492 / 1753 | 25020 / 25720 / 25731 | 11.2 / 10.4 / 11.6 |
| `vibe-todo` | open | 2/2 / 2/2 / 2/2 | 152 / 85 / 70 | 5168 / 3876 / 3466 | 30565 / 27644 / 25368 | 21.0 / 16.9 / 17.2 |
| `vibe-shortener` | open | 2/2 / 2/2 / 2/2 | 145 / 35 / 86 | 4822 / 2574 / 4245 | 27622 / 23634 / 33854 | 20.0 / 17.0 / 20.0 |
| `open-decorators` | open | 2/2 / 2/2 / 2/2 | 53 / 22 / 20 | 2998 / 1625 / 1352 | 25786 / 23738 / 23234 | 15.4 / 10.2 / 8.2 |
| `tmpl-be-archive` | fixture | 2/2 / 2/2 / 2/2 | 92 / 54 / 70 | 6040 / 7684 / 7064 | 39140 / 49035 / 38532 | 26.9 / 39.5 / 33.0 |
| `tmpl-fe-datepicker` | fixture | 2/2 / 2/2 / 2/2 | 360 / 20 / 20 | 8104 / 3150 / 3053 | 47568 / 38172 / 38950 | 38.2 / 21.9 / 22.0 |

## Notas

- Isolamento de braços via `XDG_CONFIG_HOME` dedicado (`opencode.json` = `{}`), validado ao vivo com resposta `NONE` / `PONYTAIL` / `MUSTELTAIL`.
- Sem os passes de LLM-as-judge (`judge.py` / `complete.py`) em Claude Sonnet.
- Tarefas cirúrgicas usam os mesmos scorers determinísticos de `tasks.py` e `_selfcheck_split` do `run.py` original (self-check inline conta como teste, não como bloat).
