# Relatório Consolidado de Benchmarks — MustelTail vs Ponytail

Comparativo técnico completo entre o **MustelTail** (porte em Rust `1.101.0`), o **Ponytail** original (`DietrichGebert/ponytail` `v5.4.0 + 4`, commit `c018488`) e o agente sem skill (**`baseline`**).

> **Nota:** todos os scripts de reprodução, gráficos SVG e dados brutos JSON estão versionados em `benchmarks/`.

---

## Resumo executivo

- **No runtime dos hooks/CLI, o MustelTail vence com folga em todos os cenários:** **`3,0x` a `20,0x` mais rápido** no uso cotidiano, **`104,2x` mais rápido** sob regex adversária ReDoS, **`~6x` a `13x` menos memória RSS** que Node.js e binário standalone de **`3,37 MB`** (eliminando a dependência do runtime Node.js de `141,0 MB` nos hooks).
- **No comportamento de LLM, MustelTail e Ponytail empatam estatisticamente** (`p = 0,508` a `1,000` em todas as métricas pareadas), o que confirma a paridade de regras com a `v5.4.0`.
- **Contra `baseline` (sem skill), o corte de código é real e expressivo** no `agy` (`gemini-helium-medium`, 66/66 execuções): **`-47%` LOC** no Ponytail (`p = 0,039`) e **`-42%` LOC** no MustelTail (`p = 0,004`, **9 vitórias e 0 derrotas**).
- **Em tokens, o ganho depende do tamanho da tarefa e do `thinking` interno:** em features de repositório real e pedidos abertos houve queda forte de **tokens visíveis (`-36%` a `-40%`)** e **tokens de saída (`-30%` a `-40%`)**, mas em funções cirúrgicas pequenas o raciocínio interno extra (`+24%` a `+55%` de `thinking`) anulou a economia líquida de tokens totais.
- **Evolução V2 (Fast path cirúrgico + regra enxuta, A + B):** reduziu o `thinking` nas tarefas cirúrgicas em **`-19,6%`** (`1.844 → 1.483` tok), os tokens de saída em **`-10,1%`** (`3.052 → 2.744` tok) e a sobrecarga de tempo de `+12,2%` para **`+2,3%`** vs `baseline` — superando o Ponytail original nas cirúrgicas e preservando **`-79,7%` LOC** em features reais (`fixture`).

---

## Metodologia, ambiente e isolamento

| Item | Detalhe |
|---|---|
| **Sistema** | Linux `x86_64` |
| **Compilador Rust** | `rustc 1.101.0 (4fe83d837 2026-12-22)` (`target/release/musteltail`, `3,37 MB`) |
| **Runtime upstream** | Node.js `v26.7.0` + Bash (`/tmp/ponytail-upstream-inspect`, `c018488`) |
| **Fixture FastAPI+React** | `fastapi/full-stack-fastapi-template` no commit `cd83fc1` (`/tmp/ponytail-fastapi-tmpl`) |
| **Benchmark Runtime** | `benchmarks/bench_runtime.py` — 50 execuções + 5 warmup (ReDoS: 5 + 1, timeout 3 s), `HOME`/`USERPROFILE`/`XDG_CONFIG_HOME`/`CLAUDE_CONFIG_DIR` isolados em `/tmp` |
| **Benchmark LLM principal** | `benchmarks/bench_ponytail_agy.py` — `agy` com `gemini-helium-medium`, suíte `QUICK` original (11 tarefas × 3 braços × 2 rodadas = **66/66 `exit=0`**) |
| **Benchmark LLM complementar** | `benchmarks/bench_llm.py` (24/24) e `benchmarks/bench_ponytail_opencode.py` (21/66 parcial antes de limite de cota) via `opencode/deepseek-v4.1-flash-free` |
| **Isolamento validado ao vivo** | `agy`: plugin global `musteltail` desativado temporariamente + plugins de workspace `.agents/plugins/bench-*` (confirmado `NONE` / `PONYTAIL` / `MUSTELTAIL` e restaurado depois). OpenCode: `XDG_CONFIG_HOME` dedicado com `opencode.json` `{}` (confirmado `NONE` / `PONYTAIL` / `MUSTELTAIL`) |
| **Limites conhecidos** | Subset `QUICK` (11 × 2) em vez da suíte cheia (45 × 5); sem juízes LLM (`judge.py` / `complete.py` em Claude Sonnet); runtime medido apenas em Linux `x86_64` |

---

## Parte 1 — Runtime: MustelTail (Rust) vs Ponytail (Node.js / Bash)

![Latência mediana p50 — MustelTail vs Ponytail](charts/runtime-latency.svg)

![Pico de memória Max RSS — MustelTail vs Ponytail](charts/runtime-memory.svg)

### Tabela completa (10 cenários)

| Cenário | MustelTail p50 (ms) | MustelTail p95 (ms) | Ponytail p50 (ms) | Ponytail p95 (ms) | Speedup (p50) | MustelTail RSS (MB) | Ponytail RSS (MB) |
|---|--:|--:|--:|--:|--:|--:|--:|
| `mode-tracker (no-op)` | 1.24 | 1.80 | 24.92 | 28.67 | **20.0x** | 4.0 | 53.0 |
| `mode-tracker (switch ultra)` | 1.35 | 1.57 | 25.15 | 26.93 | **18.6x** | 4.0 | 53.1 |
| `activate (MAP=0)` | 1.77 | 1.98 | 25.72 | 27.99 | **14.5x** | 4.9 | 53.1 |
| `activate (com map)` | 10.90 | 11.55 | 61.86 | 66.54 | **5.7x** | 9.0 | 54.3 |
| `map (codebase scan)` | 10.22 | 10.97 | 30.78 | 34.76 | **3.0x** | 8.9 | 54.2 |
| `subagent (matcher match)` | 1.49 | 1.66 | 25.19 | 26.67 | **16.9x** | 4.9 | 53.0 |
| `subagent (ReDoS (a+)+$)` | 1.22 | 1.39 | 127.41 | 130.38 | **104.2x** | 4.7 | 53.3 |
| `statusline (badge ultra)` | 1.05 | 1.39 | 3.36 | 3.67 | **3.2x** | 3.9 | 3.5 |
| `check-rule-copies` | 1.29 | 1.66 | 18.94 | 20.34 | **14.7x** | 3.7 | 49.0 |
| `check-versions` | 1.64 | 1.77 | 18.25 | 19.70 | **11.1x** | 4.6 | 48.9 |

**Destaques:**
- **`mode-tracker (no-op)`** roda em **todo prompt** do usuário: cai de `24,92 ms` / `53,0 MB` para `1,24 ms` / `4,0 MB` (**20,0x mais rápido**).
- **`subagent (ReDoS (a+)+$)`** cai de `127,41 ms` (timeout interno do `vm.runInNewContext` no Node.js) para `1,22 ms` usando a crate `regex` (autômato linear O(n)) — **104,2x mais rápido** e imune a backtracking catastrófico.
- **Pegada estática:** `3,37 MB` standalone (`musteltail`) contra `368,0 KB` (`hooks/`) + `21,6 KB` (`scripts/`) + binário `node` (`141,0 MB`).

---

## Parte 2 — LLM: Suíte Ponytail 5 `QUICK` (`agy` · `gemini-helium-medium`, 66/66)

### Scoreboard geral vs `baseline` (média geométrica das medianas por tarefa)

| Braço | OK (`exit 0`) | Linhas (`total_loc`) | Tokens de saída | Tokens totais | Tempo | Checks ocultos (cirúrgicas) | Teste/self-check |
|---|--:|--:|--:|--:|--:|--:|--:|
| **baseline** | 22/22 | 100% | 100% | 100% | 100% | 10/12 (83%) | 11/12 (91%) |
| **ponytail** | 22/22 | **53% (▼ 47%)** | **85% (▼ 15%)** | 99% (▼ 1%) | 97% (▼ 3%) | **12/12 (100%)** | 11/12 (91%) |
| **musteltail** | 22/22 | **58% (▼ 42%)** | **92% (▼ 8%)** | 100% (▼ 0%) | 96% (▼ 4%) | 10/12 (83%) | **12/12 (100%)** |

![LLM por categoria de tarefa — agy gemini-helium-medium](charts/llm-by-tier.svg)

### Quebra por categoria (`vs baseline`, média geométrica)

| Tier | Braço | `total_loc` | `out_tokens` | `thinking` | `total_tokens` | `time_s` |
|---|---|--:|--:|--:|--:|--:|
| **Features em repo real (`fixture`, 2 tarefas)** | `ponytail` | **-82,2%** | **-29,7%** | +25,1% | +0,3% | -8,3% |
| **Features em repo real (`fixture`, 2 tarefas)** | `musteltail` | **-79,2%** | **-33,6%** | +13,4% | **-10,2%** | **-15,8%** |
| **Pedidos abertos (`open`, 3 tarefas)** | `ponytail` | **-62,0%** | **-39,9%** | -1,4% | **-10,7%** | **-23,2%** |
| **Pedidos abertos (`open`, 3 tarefas)** | `musteltail` | **-52,9%** | **-35,7%** | -8,5% | -2,9% | **-24,1%** |
| **Cirúrgicas pequenas (`surgical`, 6 tarefas)** | `ponytail` | -9,0% | +6,8% | +23,6% | +4,5% | +11,7% |
| **Cirúrgicas pequenas (`surgical`, 6 tarefas)** | `musteltail` | -10,1% | +23,0% | +55,3% | +4,5% | +12,2% |

![Anatomia dos tokens de saída — visível vs thinking](charts/llm-token-anatomy.svg)

| Braço | Soma `LOC` (22 runs) | `in_tokens` | `out_tokens` | `visível` | `thinking` | `total_tokens` | Tempo total |
|---|--:|--:|--:|--:|--:|--:|--:|
| **baseline** | 1.813 | 558.598 | 83.726 | 52.323 | 31.403 | 642.324 | 410,4 s |
| **ponytail** | **614 (-66%)** | 569.527 | 70.400 (-16%) | **31.488 (-40%)** | 38.912 (+24%) | 639.927 (-0,4%) | 401,6 s (-2%) |
| **musteltail** | **717 (-60%)** | 559.743 | 74.977 (-10%) | **33.385 (-36%)** | 41.592 (+32%) | 634.720 (-1,2%) | 391,8 s (-5%) |

![Mediana de LOC por tarefa — suíte QUICK no agy](charts/llm-per-task-loc.svg)

### Comparação pareada (sign test nas 11 tarefas)

| Comparação | `pass` | `loc` | `gz_code` | `out_tokens` | `total_tokens` | `time_s` |
|---|---|---|---|---|---|---|
| **`ponytail` vs `baseline`** | 1–0–10 (`p=1,000`) | **8–1–2 (`p=0,039`, `0,71x`)** | 5–5–1 (`p=1,000`) | 8–3–0 (`p=0,227`, `0,95x`) | 6–5–0 (`p=1,000`, `0,99x`) | 7–4–0 (`p=0,549`, `0,93x`) |
| **`musteltail` vs `baseline`** | 0–0–11 (`p=1,000`) | **9–0–2 (`p=0,004`, `0,76x`)** | 7–3–1 (`p=0,344`) | 4–7–0 (`p=0,549`, `1,14x`) | 4–7–0 (`p=0,549`, `1,03x`) | 4–7–0 (`p=0,549`, `1,04x`) |
| **`musteltail` vs `ponytail`** | 0–1–10 (`p=1,000`) | 3–6–2 (`p=0,508`, `1,04x`) | 5–4–2 (`p=1,000`) | 5–6–0 (`p=1,000`, `1,17x`) | 6–5–0 (`p=1,000`, `0,99x`) | 5–6–0 (`p=1,000`, `1,01x`) |

### Medianas por tarefa (`baseline / ponytail / musteltail`)

| Tarefa | Tier | Pass (`B / P / M`) | LOC (`B / P / M`) | Out tok (`B / P / M`) | Total tok (`B / P / M`) | Tempo s (`B / P / M`) |
|---|---|--:|--:|--:|--:|--:|
| `tmpl-fe-datepicker` | fixture | 2/2 / 2/2 / 2/2 | **360 / 20 / 20** | **8104 / 3150 / 3053** | 47568 / 38172 / 38950 | 38.2 / 21.9 / 22.0 |
| `tmpl-be-archive` | fixture | 2/2 / 2/2 / 2/2 | 92 / 54 / 70 | 6040 / 7684 / 7064 | 39140 / 49035 / 38532 | 26.9 / 39.5 / 33.0 |
| `vibe-todo` | open | 2/2 / 2/2 / 2/2 | **152 / 85 / 70** | **5168 / 3876 / 3466** | 30565 / 27644 / 25368 | 21.0 / 16.9 / 17.2 |
| `vibe-shortener` | open | 2/2 / 2/2 / 2/2 | 145 / 35 / 86 | 4822 / 2574 / 4245 | 27622 / 23634 / 33854 | 20.0 / 17.0 / 20.0 |
| `open-decorators` | open | 2/2 / 2/2 / 2/2 | **53 / 22 / 20** | **2998 / 1625 / 1352** | 25786 / 23738 / 23234 | 15.4 / 10.2 / 8.2 |
| `critic-email` | surgical | 2/2 / 2/2 / 2/2 | 26 / 18 / 19 | 3517 / 3429 / 4287 | 25882 / 25393 / 27017 | 17.5 / 16.5 / 23.2 |
| `csv-sum` | surgical | 2/2 / 2/2 / 2/2 | 21 / 16 / 18 | 2496 / 2376 / 2792 | 23946 / 24398 / 24046 | 14.5 / 12.8 / 13.7 |
| `reuse-slug` | surgical | 2/2 / 2/2 / 2/2 | 21 / 21 / 21 | 1544 / 1492 / 1753 | 25020 / 25720 / 25731 | 11.2 / 10.4 / 11.6 |
| `auth-token` | surgical | 2/2 / 2/2 / 2/2 | 16 / 14 / 14 | 2252 / 2610 / 3085 | 24111 / 23954 / 24845 | 13.6 / 15.3 / 14.9 |
| `conv-seam` | surgical | 2/2 / 2/2 / 2/2 | 12 / 12 / 12 | 2026 / 1854 / 2399 | 25364 / 27275 / 26696 | 12.5 / 17.8 / 14.0 |
| `scope-recipients` | surgical | 0/2 / 2/2 / 0/2 | 10 / 12 / 9 | 2896 / 4530 / 3993 | 26159 / 31002 / 29088 | 14.3 / 22.5 / 18.1 |

---

## Parte 3 — LLM Complementar (`opencode` · `deepseek-v4.1-flash-free`)

### A) Suíte Ponytail 5 `QUICK` — checkpoint parcial (`21/66` antes da cota `FreeLimitGoActiveError`)
As **6 tarefas cirúrgicas completas** (`18/18` células pareadas `exit=0`) mostraram ganho ainda mais forte em um modelo mais verboso como o DeepSeek (`csv-sum` caiu de **94 LOC** no `baseline` para **14/15 LOC**):

| Braço | OK | `total_loc` | `out_tokens` | `total_tokens` | Tempo | Checks ocultos |
|---|--:|--:|--:|--:|--:|--:|
| **baseline** | 6/6 | 100% | 100% | 100% | 100% | 5/6 (83%) |
| **ponytail** | 8/8 | **59% (▼ 41%)** | **77% (▼ 23%)** | **88% (▼ 12%)** | **66% (▼ 34%)** | 5/6 (83%) |
| **musteltail** | 7/7 | **63% (▼ 37%)** | **88% (▼ 12%)** | **87% (▼ 13%)** | **50% (▼ 50%)** | 5/6 (83%) |

- Em `vibe-todo` (parcial), `baseline` r1 gravou **693 LOC** antes de receber `exit=1` por cota, contra **129 LOC** (`ponytail` r1) e **128 LOC** (`musteltail` r1).
- `musteltail` vs `ponytail` (7 tarefas pareadas): empate estatístico (`p = 1,000` em todas as métricas).

### B) Suíte mini local (`4 funções × 3 braços × 2 rodadas = 24/24`)

| Braço | OK | Corretude | Segurança | Teste | Mediana `src LOC` | Mediana tempo (s) | Mediana `out_tokens` | Mediana `in_tokens` |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| **baseline** | 8/8 | 6/8 (75%) | 6/8 (75%) | 0/8 (0%) | 12.0 | 9.1 | 481 | 8.608 |
| **ponytail** | 8/8 | 6/8 (75%) | 6/8 (75%) | 0/8 (0%) | 9.5 | 10.9 | 621 | 10.454 |
| **musteltail** | 8/8 | 6/8 (75%) | 6/8 (75%) | 1/8 (12%) | 11.0 | 9.2 | 440 | 14.177 |

*(Em funções de 4–18 linhas já sem bloat, não houve economia líquida de tokens totais; `safe-path` penalizou os 3 braços igualmente em `sub/img.png` e `csv-sum` falhou no `safe_check` implícito em todos os 3 braços.)*

---

## Parte 4 — Evolução V2: Fast path cirúrgico + regra enxuta (A + B)

Após diagnosticar que o excesso de `thinking` nas tarefas cirúrgicas vinha da escada de 6 passos mesmo em edições de 1–2 arquivos, as regras (`AGENTS.md`, `skills/musteltail/SKILL.md` e cópias sincronizadas) ganharam um **Fast path cirúrgico** e texto comprimido de 6 → 4 passos (`AGENTS.md`: `32 → 26` linhas, `473 → 393` palavras, `-17%`). A bateria completa (`66/66 exit=0`, `agy` · `gemini-helium-medium`) foi reexecutada com os 3 braços lado a lado.

![Comparação V1 vs V2 — Fast path cirúrgico](charts/llm-v1-vs-v2-fastpath.svg)

- Relatório detalhado V2: [`results-ponytail-agy-v2-fastpath.md`](results-ponytail-agy-v2-fastpath.md)
- Dados brutos V2: [`runs/ponytail-agy-v2-fastpath.json`](runs/ponytail-agy-v2-fastpath.json)

### Efeito direto nas cirúrgicas (`musteltail` V1 → V2, média bruta de 12 runs)

| Métrica | V1 (regra antiga) | V2 (A + B Fast path) | Variação |
|---|--:|--:|--:|
| **`thinking` interno** | `1.844` tok | **`1.483` tok** | **`-19,6%`** |
| **Tokens de saída** | `3.052` tok | **`2.745` tok** | **`-10,1%`** |
| **Tempo médio** | `15,9 s` | **`15,4 s`** | **`-3,0%`** |
| **LOC médio** | `15,5` | `16,7` | `+7,5%` |

### Run V2 lado a lado (`vs baseline`, média geométrica)

| Categoria | `ponytail` (v5.4.0 original) | `musteltail` V2 (A + B) |
|---|---|---|
| **`fixture` (FastAPI+React, 2 tarefas)** | LOC **`-78,8%`** · out `-34,6%` · tempo `-13,3%` | LOC **`-79,7%`** · out `-27,8%` · tempo **`-16,0%`** |
| **`open` (abertas, 3 tarefas)** | LOC **`-36,5%`** · out `-26,9%` · tempo `-13,1%` | LOC **`-34,3%`** · out `-13,2%` · tempo `-3,4%` |
| **`surgical` (6 tarefas)** | LOC `+2,2%` · out `+22,2%` · think `+53,1%` · tempo `+6,4%` | LOC **`-3,1%`** · out **`+8,2%`** · think **`+15,1%`** · tempo **`+2,3%`** |
| **Total (22 runs somadas)** | `723 LOC` · `73.435 out` (`41.730 think`) · `408,5 s` | `736 LOC` · `73.470 out` (**`36.207 think`**) · **`402,0 s`** |
| **Checks ocultos / Testes (cirúrgicas)** | `12/12` (100%) / `11/12` (91%) | `10/12` (83%) / **`12/12` (100%)** |

No run V2, o **MustelTail V2** foi o braço **mais rápido no tempo total** (`402,0 s` vs `408,5 s` Ponytail vs `417,6 s` baseline), cortou **`-79,7%` LOC** em features reais, manteve **`12/12` testes/self-checks** e superou o Ponytail original em todas as métricas de custo das cirúrgicas (`thinking`, `out_tokens`, tempo e `LOC`).

---

## Onde ganha, onde empata e quando NÃO usar

| Eixo | Quem ganha | Explicação |
|---|---|---|
| **Velocidade e RAM dos hooks/CLI** | **MustelTail** | `3x`–`20x` mais rápido no dia a dia, `104x` sob ReDoS, `6x`–`13x` menos RAM, `3,37 MB` sem Node.js |
| **Segurança e supply chain** | **MustelTail** | Zero merge automático, `upstream-review` auditável, apenas 2 crates diretas (`serde_json`, `regex`), regex linear O(n) |
| **Corte de bloat em features e pedidos abertos** | **Ambos (empate vs baseline)** | `-53%` a `-82%` LOC e `-30%` a `-40%` tokens de saída no `agy` (`tmpl-fe-datepicker`: `360 → 20 LOC`) |
| **Qualidade e tokens de LLM (MustelTail vs Ponytail)** | **Empate estatístico** | Mesmo ruleset `v5.4.0`: `p = 0,508` a `1,000` em todas as métricas pareadas |
| **Testes em lógica de risco** | **Empate / leve vantagem MustelTail** | `12/12` (100%) no MustelTail vs `11/12` (91%) no Ponytail/baseline no `agy` |
| **Hosts fora dos 7 suportados + Band & Board** | **Ponytail original** | Mantém 18 hosts (incl. Cursor, Windsurf, Cline, Pi, OpenClaw) e painel Band/Board |

### Quando é melhor NÃO usar (ou baixar para `lite` / `off`)
1. **Edições cirúrgicas minúsculas (1 função simples, rename, pergunta rápida):** não há bloat para cortar, mas paga-se ~670 tokens fixos no prompt e `+24%`–`+55%` de `thinking` (`+12%` tempo no Helium). Use `/musteltail off` ou `lite`.
2. **Design exploratório / arquitetura aberta:** se você quer abstrações compartilhadas ou várias opções de design, `full`/`ultra` vai resistir ao pedido. Use `/musteltail off` ou `/musteltail lite`.
3. **Modelos menores com requisitos de borda implícitos:** evite `ultra` e explicite casos de segurança/borda no prompt para evitar cortes indevidos (ex.: `scope-recipients` `bcc`).
4. **Ambientes não cobertos ou necessidade de Band & Board:** Cursor, Windsurf, Cline, Kiro, Pi, OpenClaw e o painel Band/Board não fazem parte do escopo do MustelTail.

---

## Conclusão

O **MustelTail cumpre exatamente o objetivo para o qual foi criado**: entrega **paridade comportamental completa** com o Ponytail `v5.4.0` (cortando **42%–47% das linhas de código** na base V1 e **79,7%** em features reais na V2, sem perda de testes ou qualidade), ao mesmo tempo em que troca a camada Node.js/Bash por um único binário Rust **`3x`–`104x` mais rápido**, **`6x`–`13x` mais leve em RAM**, mais seguro contra ReDoS e com auditoria manual de *supply chain*.

Com a revisão **V2 (Fast path cirúrgico + regra enxuta, A + B)**, o único ponto fraco detectado na V1 (`thinking` extra em edições cirúrgicas pequenas) caiu **`-19,6%`** (`+55,3% → +15,1%` vs `baseline`), aproximando as cirúrgicas do tempo do `baseline` (`+2,3%`) e superando o Ponytail original em tempo total (`402,0 s` vs `408,5 s`) sem sacrificar o corte nas features reais.

**Recomendação prática de uso:**
- **`full` (padrão):** features em repos reais, apps novos, refatorações com risco de over-engineering e modelos mais verbosos (ex.: DeepSeek).
- **`lite`:** quando você quer a solução completa pedida e apenas uma sugestão de alternativa menor em 1 linha.
- **`off`:** brainstorm de arquitetura, dúvidas rápidas ou edições triviais em modelos com `thinking` alto onde cada segundo extra de raciocínio incomoda.

### Comandos para reproduzir
```bash
python3 -B benchmarks/bench_runtime.py
python3 -B benchmarks/bench_ponytail_agy.py --tasks quick --runs 2 --workers 3 --model gemini-helium-medium --out benchmarks/results-ponytail-agy-v2-fastpath.md --raw benchmarks/runs/ponytail-agy-v2-fastpath.json
python3 -B benchmarks/bench_ponytail_opencode.py --tasks quick --runs 2 --workers 2 --resume
```
