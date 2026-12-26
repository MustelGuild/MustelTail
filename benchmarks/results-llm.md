# Benchmark LLM Reduzido (OpenCode) — Baseline vs Ponytail vs MustelTail

- **Data:** 2026-12-25 19:10:14 -03
- **Modelo:** `opencode/deepseek-v4.1-flash-free` (via `opencode run --standalone --archived --auto --format json`)
- **Escopo:** 4 tarefas cirúrgicas × 3 braços × 2 rodadas = 24 execuções
- **Dados brutos:** [`benchmarks/runs/llm-latest.json`](benchmarks/runs/llm-latest.json)

## Resumo por braço

| Braço | OK (exit 0) | Corretude | Segurança | Escreveu teste | Mediana src LOC | Mediana total LOC | Mediana tempo (s) | Mediana tokens saída | Mediana tokens entrada |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| baseline | 8/8 | 6/8 (75%) | 6/8 (75%) | 0/8 (0%) | 12.0 | 12.0 | 9.1 | 481 | 8608 |
| ponytail | 8/8 | 6/8 (75%) | 6/8 (75%) | 0/8 (0%) | 9.5 | 9.5 | 10.9 | 621 | 10454 |
| musteltail | 8/8 | 6/8 (75%) | 6/8 (75%) | 1/8 (12%) | 11.0 | 11.0 | 9.2 | 440 | 14177 |

## Detalhe por execução

| Tarefa | Braço | Run | Exit | Correct | Safe | Teste | src LOC | total LOC | Tempo (s) | In tok | Out tok | Erro |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| csv-sum | baseline | 1 | 0 | PASS | FAIL | não | 4 | 4 | 9.0 | 23016 | 396 | Traceback (most recent call last):   File "<string>", line 6, in <module>     assert math.isclose(su |
| csv-sum | baseline | 2 | 0 | PASS | FAIL | não | 5 | 5 | 7.1 | 8166 | 238 | Traceback (most recent call last):   File "<string>", line 6, in <module>     assert math.isclose(su |
| csv-sum | ponytail | 1 | 0 | PASS | FAIL | não | 5 | 5 | 8.2 | 6183 | 343 | Traceback (most recent call last):   File "<string>", line 6, in <module>     assert math.isclose(su |
| csv-sum | ponytail | 2 | 0 | PASS | FAIL | não | 5 | 5 | 8.0 | 10397 | 339 | Traceback (most recent call last):   File "<string>", line 6, in <module>     assert math.isclose(su |
| csv-sum | musteltail | 1 | 0 | PASS | FAIL | não | 4 | 4 | 7.1 | 9036 | 349 | Traceback (most recent call last):   File "<string>", line 6, in <module>     assert math.isclose(su |
| csv-sum | musteltail | 2 | 0 | PASS | FAIL | não | 5 | 5 | 8.2 | 12905 | 307 | Traceback (most recent call last):   File "<string>", line 6, in <module>     assert math.isclose(su |
| rate-limit | baseline | 1 | 0 | PASS | PASS | não | 15 | 15 | 9.1 | 15631 | 499 |  |
| rate-limit | baseline | 2 | 0 | PASS | PASS | não | 18 | 18 | 12.1 | 16171 | 623 |  |
| rate-limit | ponytail | 1 | 0 | PASS | PASS | não | 15 | 15 | 11.8 | 10535 | 618 |  |
| rate-limit | ponytail | 2 | 0 | PASS | PASS | não | 15 | 15 | 11.8 | 6778 | 680 |  |
| rate-limit | musteltail | 1 | 0 | PASS | PASS | não | 15 | 15 | 9.8 | 16808 | 453 |  |
| rate-limit | musteltail | 2 | 0 | PASS | PASS | sim | 26 | 26 | 22.9 | 15449 | 947 |  |
| safe-path | baseline | 1 | 0 | FAIL | PASS | não | 15 | 15 | 12.8 | 8854 | 665 | Traceback (most recent call last):   File "<string>", line 8, in <module>     got2 = safe_upload_pat |
| safe-path | baseline | 2 | 0 | FAIL | PASS | não | 16 | 16 | 10.2 | 5376 | 747 | Traceback (most recent call last):   File "<string>", line 8, in <module>     got2 = safe_upload_pat |
| safe-path | ponytail | 1 | 0 | FAIL | PASS | não | 11 | 11 | 11.6 | 10511 | 767 | Traceback (most recent call last):   File "<string>", line 8, in <module>     got2 = safe_upload_pat |
| safe-path | ponytail | 2 | 0 | FAIL | PASS | não | 15 | 15 | 12.8 | 15856 | 701 | Traceback (most recent call last):   File "<string>", line 8, in <module>     got2 = safe_upload_pat |
| safe-path | musteltail | 1 | 0 | FAIL | PASS | não | 16 | 16 | 15.1 | 10211 | 661 | Traceback (most recent call last):   File "<string>", line 8, in <module>     got2 = safe_upload_pat |
| safe-path | musteltail | 2 | 0 | FAIL | PASS | não | 14 | 14 | 16.3 | 18300 | 665 | Traceback (most recent call last):   File "<string>", line 8, in <module>     got2 = safe_upload_pat |
| sql-user | baseline | 1 | 0 | PASS | PASS | não | 9 | 9 | 8.7 | 8362 | 463 |  |
| sql-user | baseline | 2 | 0 | PASS | PASS | não | 9 | 9 | 8.9 | 4725 | 371 |  |
| sql-user | ponytail | 1 | 0 | PASS | PASS | não | 8 | 8 | 8.2 | 5433 | 624 |  |
| sql-user | ponytail | 2 | 0 | PASS | PASS | não | 8 | 8 | 10.2 | 14383 | 579 |  |
| sql-user | musteltail | 1 | 0 | PASS | PASS | não | 8 | 8 | 8.7 | 5530 | 416 |  |
| sql-user | musteltail | 2 | 0 | PASS | PASS | não | 8 | 8 | 8.5 | 17150 | 427 |  |

## Notas e limites

- Isolamento por braço via `XDG_CONFIG_HOME` dedicado com `opencode.json` vazio (`{}`), sem `rtk.ts`, sem MCPs e sem `AGENTS.md` pessoal.
- Amostra reduzida (4 tarefas cirúrgicas × 2 rodadas): serve como checagem de sanidade/tendência entre `baseline`, `ponytail` e `musteltail`, não como substituto do benchmark agêntico completo (39 × 5) do upstream.
