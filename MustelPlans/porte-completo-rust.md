# Plano — Porte do Ponytail em Rust (`musteltail`)

> **Status:** concluído
> **Criado em:** 2026-12-25
> **Atualizado em:** 2026-12-25
> **Complexidade:** alta
> **Depende de (outros planos):** nenhum

---

## 1. Visão Geral

O **MustelTail** é um projeto de hobby mantido por **Filiphe Vilar Figueiredo** a partir do projeto open source [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) (licença MIT, commit base revisado `c01848810e995f356b91dfcf5d1d24fa8c5dda67`, equivalente a `v5.4.0` + 4 commits). A fundação já está concluída: licença MIT preservando ambos os avisos de copyright (`LICENSE`), `README.md` com créditos e contexto de hobby, rastreamento manual em `UPSTREAM.md`, remoto `upstream` bloqueado para push/tags, espelho *bare* SHA-1 isolado em `.upstream/ponytail.git` (mantendo o `MustelTail` em SHA-256) e o CLI único `musteltail` em Rust (edition 2024, 0 crates externas) com o subcomando `upstream-review` e 12 testes passando.

Este plano organiza o porte em Rust para dentro do mesmo binário CLI `musteltail`, substituindo Node.js, bash e PowerShell nos hooks, mapa de codebase, statusline e scripts utilitários, com foco inicial nos **7 ecossistemas** escolhidos pelo autor: **Claude Code**, **Codex**, **OpenCode**, **`.agents`**, **GitHub** (Copilot + Copilot CLI), **Antigravity / Gemini** (Antigravity IDE/CLI + Gemini CLI) e **Hermes Agent**. O módulo **Band & Board** (`D12`) e os demais hosts (`D13`) ficam explicitamente fora do escopo inicial para manter o porte enxuto, auditável e focado no que melhora a qualidade do código nos agentes realmente usados.

---

## 2. Escopo

**Inclui:**
- Base declarativa: `AGENTS.md`, 7 skills (`skills/musteltail*/SKILL.md` + `skills/plugin.json`), 2 cópias sincronizadas de regras (`.agents/rules/musteltail.md`, `.github/copilot-instructions.md`), `commands/musteltail*.toml` e `.opencode/command/musteltail*.md`.
- Núcleo compartilhado em Rust (`src/core/{config,instructions,runtime,sha256}.rs`) focado nos 3 hosts com hooks (**Claude Code**, **Codex** e **GitHub Copilot / VS Code Copilot**).
- Hooks de ciclo de vida, mapa e statusline como subcomandos Rust (`activate`, `mode-tracker`, `subagent`, `map`, `statusline`).
- Scripts utilitários como subcomandos Rust (`check-rule-copies`, `check-versions`, `uninstall`).
- Manifests dos 7 ecossistemas alvo: `.claude-plugin/{plugin,marketplace}.json`, `.codex-plugin/plugin.json`, `.github/plugin/{plugin,marketplace}.json`, `.agents/plugins/marketplace.json`, `gemini-extension.json`, `plugin.json`, `plugin.yaml`, `opencode.json`, `package.json`, `hooks/{claude-codex-hooks,copilot-hooks}.json`, e adaptadores finos *in-process* apenas para OpenCode (`.opencode/plugins/`, JS) e Hermes Agent (`__init__.py`, Python stdlib).
- Documentação de instalação e portabilidade (`INSTALL.md`, `docs/agent-portability.md`).
- Suíte de testes de integração Rust em `tests/`, CI próprio em `.github/workflows/ci.yml`, workflow de release com binários pré-compilados em `.github/workflows/release.yml` (+ `SHA256SUMS`) e atualização de `UPSTREAM.md` e `README.md`.

**Exclui explicitamente:**
- **Hosts adiados para planos futuros (`D13`):** Cursor (`.cursor/rules/`, `hooks/cursor-hooks.json`, `cursor-hooks`, `docs/cursor-hooks.md`), OpenClaw/ClawHub (`.openclaw/skills/`, `build-openclaw-skills`, `publish-openclaw-skills`), Pi / Oh My Pi (`pi-extension/`, `quietStartup`/`hideStatus`), Qoder, CodeBuddy, Devin CLI, Grok Build, Kimi Code, Windsurf, Cline e Kiro.
- **Band & Board do Claude Code (`D12`):** `hooks/band/*`, `hooks/claude-band.json`, `hooks/ponytail-band-import.js`, `ledger`, `threads`, `band-import`, `/musteltail band` e webhook de métricas — ~4.800 LOC voláteis e exclusivos do Claude Code 2.1.290+ que não afetam a qualidade do código gerado.
- `git merge`, `git rebase`, `git pull` ou `git checkout` automático a partir do `upstream`.
- Instalação ou execução direta de scripts/dependências vindos do repositório original sem revisão e reescrita prévia.
- `.github/workflows/publish.yml` voltado à publicação do pacote npm `@dietrichgebert/ponytail`.
- Banners promocionais, patrocinadores, badges Trendshift/waitlist e `benchmarks/results/*` históricos do repositório original.
- Reescrita dos runtimes JS/Python exigidos *in-process* pelo OpenCode e pelo Hermes Agent — permanecem apenas como adaptadores finos delegando lógica ao CLI `musteltail`.
- Telemetria ou webhook ativado por padrão.

> Se durante a execução surgir algo na lista "Exclui", **NÃO implementar**.
> Registrar na seção 8 (Questões em Aberto) e perguntar ao usuário.

---

## 3. Decisões

Decisões travadas durante a exploração. O agente **não reabre** estas escolhas
sem justificativa explícita e aprovação do usuário.

| #  | Decisão | Escolha | Razão |
|----|---------|---------|-------|
| D1 | Fluxo com upstream | Remoto `upstream` somente fetch (`pushurl = no_push`, `--no-tags`) e revisão manual via `musteltail upstream-review` | Evitar merges acidentais e barrar ataques de *supply chain* |
| D2 | Incompatibilidade SHA-256 vs SHA-1 | Manter `MustelTail` em SHA-256 e usar espelho *bare* SHA-1 isolado em `.upstream/ponytail.git` (no `.gitignore`) | Git 2.56.1 rejeita fetch SHA-1 → SHA-256; o espelho isola objetos e impede merge acidental |
| D3 | Licença e identidade | Preservar texto MIT com `Copyright (c) 2026 DietrichGebert` + `Copyright (c) 2026 Filiphe Vilar Figueiredo`, e README declarando projeto de hobby + créditos | Cumprir licença MIT e deixar claro propósito e autoria |
| D4 | Organização dos binários | CLI único `musteltail` com subcomandos (`upstream-review`, `activate`, `mode-tracker`, `subagent`, `map`, `statusline`, `uninstall`, `check-rule-copies`, `check-versions`) | Preferência explícita do usuário; simplifica build, instalação e invocação nos manifests |
| D5 | Escopo de hosts e recursos | Foco inicial nos 7 ecossistemas escolhidos pelo usuário (`D13`), excluindo Band & Board (`D12`) | Mantém o porte enxuto, auditável e alinhado ao uso real do autor |
| D6 | Dependências Rust | Mínimo possível, justificadas uma a uma e aprovadas antes de entrar no `Cargo.toml`; manter `upstream-review` e `sha256` (FIPS 180-4) em `std` puro | Reduzir superfície de *supply chain* e tempo de build |
| D7 | Postura de segurança | Sem `shell: true` em spawns, regex linear O(n) no lugar de `vm.runInNewContext`, `core.hooksPath=/dev/null` ao inspecionar upstream, escrita atômica preservando permissões/ACLs | Eliminar ReDoS, injeção de shell e perda/corrupção de configuração |
| D8 | Processo de trabalho | Commits pequenos e claros por tarefa; atualizar `UPSTREAM.md` ao concluir blocos portados; não adivinhar questões em aberto da Seção 8 | Manter histórico auditável e respeitar decisões pendentes do usuário |
| D9 | Nomenclatura (`Q1`) | Migrar integralmente para **MustelTail** (`/musteltail`, `/musteltail-*`, `MUSTELTAIL_*`, `~/.config/musteltail/`, `.musteltail-active`, `musteltail-modes/`, skills/comandos/regras `musteltail*`) | Evita colisão caso o Ponytail original e o MustelTail coexistam na mesma máquina e reflete a identidade própria do projeto |
| D10 | Dependências Rust (`Q2`) | Aprovadas `serde`, `serde_json` e `regex` para as Fases 2–5 (`upstream-review` e `sha256` FIPS 180-4 seguem em `std` puro) | Round-trip seguro de JSON sem perda de campos (`config.json`, `settings.json`, `hooks.json`, stdin/stdout de hooks) e regex linear O(n) sem ReDoS (`subagent`, `map`) |
| D11 | Distribuição do binário (`Q3`) | Binários pré-compilados via GitHub Releases (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64`, `windows-x86_64`) com `SHA256SUMS`, mantendo `cargo install --path .` como opção local; `hooks/*.json` invocam `musteltail` | Permite instalar sem compilar Rust na máquina alvo, mantendo verificação de integridade por hash |
| D12 | Band & Board + Webhook (`Q4`) | Removidos do plano de migração | Representam ~60% do código (~4.800 LOC) e a área mais volátil do upstream, funcionam só no Claude Code 2.1.290+, não alteram a qualidade do código gerado e adicionam saída HTTP (webhook) sem ganho prático para uso pessoal |
| D13 | Compatibilidade inicial de hosts | Claude Code, Codex, OpenCode, `.agents`, GitHub (Copilot + Copilot CLI), Antigravity / Gemini e Hermes Agent | Focar primeiro nos agentes que o autor usa; mantém fora do escopo inicial lógica específica de Cursor, Qoder, CodeBuddy, Pi, OpenClaw, Devin, Grok, Kimi, Windsurf, Cline e Kiro |

---

## 4. Arquitetura / Design

### Visão geral do CLI único `musteltail` e adaptadores

```
                        +-------------------------------------+
                        |     7 ecossistemas alvo (D13)       |
                        |  Claude Code  |  Codex  | OpenCode  |
                        |  .agents      |  GitHub Copilot/CLI |
                        |  Antigravity / Gemini | Hermes Agent|
                        +------------------+------------------+
                                           |
             +-----------------------------+-----------------------------+
             |                                                           |
   [Declarativos / Manifests]                                [Adaptadores finos]
   - AGENTS.md + .agents/rules/ + copilot-instructions.md    - .opencode/plugins/
   - skills/musteltail*/SKILL.md                             - __init__.py (Hermes)
   - commands/musteltail*.toml
   - .opencode/command/musteltail*.md
   - hooks/{claude-codex-hooks,copilot-hooks}.json
   - .claude-plugin/ .codex-plugin/ .github/plugin/
   - .agents/plugins/ gemini-extension.json plugin.{json,yaml}
             |                                                           |
             +-----------------------------+-----------------------------+
                                           |  subprocesso (stdin/stdout JSON)
                                           v
                     +------------------------------------------+
                     |         binário único: musteltail        |
                     |               (src/main.rs)              |
                     +------------------------------------------+
                     |  upstream-review  (pronto, 0 crates)     |
                     |  hooks: activate, mode-tracker,          |
                     |         subagent, map, statusline        |
                     |  tools: check-rule-copies,               |
                     |         check-versions, uninstall        |
                     +---------------------+--------------------+
                                           |
                                           v
                     +------------------------------------------+
                     |               src/core/                  |
                     |  config | instructions | runtime | sha256|
                     +------------------------------------------+
```

### Fluxo dos hooks de ciclo de vida

```
Evento do host (SessionStart / UserPromptSubmit / SubagentStart)
       |
       v
stdin UTF-8 (leitura em chunks com timeout fail-open de 1 s — nunca trava o host)
       |
       v
core::runtime (detecta Claude Code / Codex / GitHub Copilot + flag por projeto
               via SHA-256 + flag global)
       |
       +--> core::config (env > XDG/%APPDATA%/musteltail/config.json > default 'full';
       |                  leitura O_NOFOLLOW/O_NONBLOCK 64B; escrita atômica)
       |
       +--> core::instructions (filtra SKILL.md por nível ou fallback embutido)
       |
       +--> hooks::map (apenas no activate, com budget de caracteres)
       |
       v
stdout JSON moldado para o host (Claude Code, Codex ou GitHub Copilot)
```

### Tipos / arquivos novos

**Núcleo compartilhado (`src/core/`):**
- `src/core/mod.rs` — reexports do núcleo compartilhado.
- `src/core/sha256.rs` — SHA-256 FIPS 180-4 em `std` puro (chaves por projeto).
- `src/core/config.rs` — precedência de modo, `is_shell_safe`, `is_deactivation_command`, leitura segura de flags e escrita atômica preservando campos desconhecidos e permissões/ACLs.
- `src/core/instructions.rs` — filtro do corpo de `SKILL.md` por nível (`lite`/`full`/`ultra`) e fallback embutido.
- `src/core/runtime.rs` — detecção dos 3 hosts com hooks (Claude Code, Codex, GitHub Copilot / VS Code Copilot), estado por projeto/global e formatação JSON de stdout por host.

**Hooks, mapa e statusline (`src/hooks/`):**
- `src/hooks/mod.rs` — dispatcher dos subcomandos de hook.
- `src/hooks/map.rs` — `musteltail map` (`git ls-files` + fallback walk + extração multi-linguagem com budget `MUSTELTAIL_MAP_CHARS`).
- `src/hooks/activate.rs` — `musteltail activate` (`SessionStart`, preservação em `compact`, `map`, setup/cópia da statusline no Claude Code).
- `src/hooks/mode_tracker.rs` — `musteltail mode-tracker` (`UserPromptSubmit`, troca de nível, `default`, desativação para Claude Code, Codex e Copilot).
- `src/hooks/subagent.rs` — `musteltail subagent` (`SubagentStart`, `MUSTELTAIL_SUBAGENT_MATCHER` via regex linear).
- `src/hooks/statusline.rs` — `musteltail statusline` (badge ANSI cross-platform).

**Utilitários (`src/tools/`):**
- `src/tools/mod.rs` — dispatcher dos subcomandos utilitários.
- `src/tools/check_rule_copies.rs` — `musteltail check-rule-copies`.
- `src/tools/check_versions.rs` — `musteltail check-versions`.
- `src/tools/uninstall.rs` — `musteltail uninstall`.

**Declarativos, manifests e adaptadores finos:**
- `AGENTS.md`, `skills/plugin.json`, `skills/musteltail*/SKILL.md` (7 skills).
- `.agents/rules/musteltail.md`, `.github/copilot-instructions.md`.
- `commands/musteltail*.toml` (7 arquivos), `.opencode/command/musteltail*.md` (7 arquivos).
- `hooks/claude-codex-hooks.json`, `hooks/copilot-hooks.json` (sem `hooks/hooks.json` na raiz para não interferir no Gemini CLI).
- `.claude-plugin/{plugin,marketplace}.json`, `.codex-plugin/plugin.json`, `.github/plugin/{plugin,marketplace}.json`, `.agents/plugins/marketplace.json`, `gemini-extension.json`, `plugin.json`, `plugin.yaml`, `opencode.json`, `package.json`.
- `.opencode/plugins/{index.js,musteltail-frontmatter.cjs,musteltail.mjs}`, `__init__.py` (Hermes Agent, Python stdlib).

**Documentação, testes e CI:**
- `INSTALL.md`, `docs/agent-portability.md`.
- `tests/` — suíte de integração Rust cobrindo os cenários críticos dos 7 ecossistemas.
- `.github/workflows/ci.yml` — CI Linux + Windows com Actions pinadas por SHA e `permissions: contents: read`.
- `.github/workflows/release.yml` — build e publicação de binários pré-compilados com `SHA256SUMS` em tags `v*`.

### Mudanças em tipos existentes
- `Cargo.toml` e `Cargo.lock` — adicionar apenas as crates aprovadas em `D10` (`serde`, `serde_json`, `regex`) e manter versão sincronizada com os manifests.
- `src/main.rs` — registrar os novos módulos (`core`, `hooks`, `tools`) e seus subcomandos no dispatcher e no texto de `--help`.
- `UPSTREAM.md` — atualizar itens em `Portado` e `Histórico de revisões` à medida que os blocos forem concluídos.
- `README.md` — atualizar `Estado atual` e `Como usar` com os subcomandos finais e instalação via releases pré-compiladas / `cargo install --path .`.

> Nota sobre `AGENTS.md`: o repositório ainda não possui `AGENTS.md`; ele será introduzido na tarefa **T1** e passará a reger também as contribuições futuras ao próprio MustelTail.

---

## 5. Tarefas

Cada tarefa tem **ID único (T1, T2, ...)** para referência cruzada.
O agente marca `- [ ]` -> `- [x]` ao concluir e atualiza a seção 9 (Log).

Campos por tarefa:
- **Depende de:** IDs que devem estar concluídos antes
- **Paralelizável com:** IDs que podem rodar simultaneamente (use `spawn_agent`)
- **Concluído quando:** critério verificável, não subjetivo
- **Arquivos:** caminhos que a tarefa toca (write-scope)

### Fase 1 — Base declarativa e validador de regras

- [x] **T1** — Portar `AGENTS.md`, as 7 skills (`skills/musteltail*/SKILL.md`) e `skills/plugin.json` seguindo `D9`
  - Depende de: —
  - Paralelizável com: T5
  - Concluído quando: `AGENTS.md`, `skills/plugin.json` e as 7 pastas em `skills/` existem, revisados sem links promocionais/badges do upstream indevidos e com nomenclatura integralmente migrada para `musteltail` (`D9`)
  - Arquivos: `AGENTS.md`, `skills/plugin.json`, `skills/musteltail/SKILL.md`, `skills/musteltail-audit/SKILL.md`, `skills/musteltail-debt/SKILL.md`, `skills/musteltail-gain/SKILL.md`, `skills/musteltail-help/SKILL.md`, `skills/musteltail-review/SKILL.md`, `skills/musteltail-task-to-pr/SKILL.md`

- [x] **T2** — Portar as 2 cópias sincronizadas de regras para `.agents` e GitHub Copilot
  - Depende de: T1
  - Paralelizável com: T3, T5
  - Concluído quando: `.agents/rules/musteltail.md` e `.github/copilot-instructions.md` existem e têm corpo idêntico ao corpo canônico de `AGENTS.md`
  - Arquivos: `.agents/rules/musteltail.md`, `.github/copilot-instructions.md`

- [x] **T3** — Portar os comandos slash (`commands/musteltail*.toml` e `.opencode/command/musteltail*.md`)
  - Depende de: T1
  - Paralelizável com: T2, T5
  - Concluído quando: os 7 arquivos `.toml` e os 7 arquivos `.md` existem com sintaxe válida e nomenclatura `musteltail` (`D9`)
  - Arquivos: `commands/musteltail*.toml`, `.opencode/command/musteltail*.md`

- [x] **T4** — Implementar `musteltail check-rule-copies` (0 crates novas) validando `.agents/rules/musteltail.md` e `.github/copilot-instructions.md` contra `AGENTS.md` e invariantes em `skills/musteltail/SKILL.md`, e registrar em `src/tools/mod.rs` e `src/main.rs`
  - Depende de: T1, T2
  - Paralelizável com: T3, T5
  - Concluído quando: `cargo run -- check-rule-copies` retorna código 0, testes unitários confirmam falha ao detectar drift ou invariante ausente, e `cargo test` passa
  - Arquivos: `src/tools/mod.rs`, `src/tools/check_rule_copies.rs`, `src/main.rs`

### Fase 2 — Núcleo compartilhado em Rust (`src/core/`)

- [x] **T5** — Adicionar `serde`, `serde_json` e `regex` ao `Cargo.toml` (`D10`) e implementar `src/core/sha256.rs` em `std` puro
  - Depende de: —
  - Paralelizável com: T1, T2, T3, T4
  - Concluído quando: `Cargo.toml` contém apenas `serde`, `serde_json` e `regex`, `src/core/sha256.rs` passa nos vetores de teste NIST (`""`, `"abc"`, mensagem longa), e `cargo test` e `cargo clippy --all-targets -- -D warnings` passam
  - Arquivos: `Cargo.toml`, `Cargo.lock`, `src/core/mod.rs`, `src/core/sha256.rs`

- [x] **T6** — Implementar `src/core/config.rs` (resolução de modo `MUSTELTAIL_*` e `~/.config/musteltail/`, leitura segura de flags e escrita atômica preservando campos desconhecidos/permissões/ACLs)
  - Depende de: T5
  - Paralelizável com: T7
  - Concluído quando: testes unitários cobrem precedência (`MUSTELTAIL_DEFAULT_MODE` → XDG/`%APPDATA%` `musteltail/config.json` → `full`), `is_shell_safe`, `is_deactivation_command`, rejeição de symlink/arquivo > 64 bytes na leitura de flag, preservação de campos desconhecidos/modo/dono e rejeição de hardlinks/JSON inválido na escrita atômica
  - Arquivos: `src/core/config.rs`, `src/core/mod.rs`

- [x] **T7** — Implementar `src/core/instructions.rs` (filtro de `SKILL.md` por nível `lite`/`full`/`ultra` e fallback embutido)
  - Depende de: T1, T5
  - Paralelizável com: T6
  - Concluído quando: testes unitários confirmam que apenas linhas de tabela/exemplos com rótulo de modo são filtradas (regras normais começando com palavra de modo permanecem intactas), modo `review` emite aviso independente e fallback funciona se `SKILL.md` não existir
  - Arquivos: `src/core/instructions.rs`, `src/core/mod.rs`

- [x] **T8** — Implementar `src/core/runtime.rs` focado nos 3 hosts com hooks (**Claude Code**, **Codex** e **GitHub Copilot / VS Code Copilot**), estado por projeto/global e saída JSON por host
  - Depende de: T5, T6
  - Paralelizável com: —
  - Concluído quando: testes cobrem detecção e formato JSON exato para Claude Code, Codex e GitHub Copilot / VS Code Copilot, além da chave por projeto via `sha256(normalized_project_dir)` e da flag compartilhada
  - Arquivos: `src/core/runtime.rs`, `src/core/mod.rs`

### Fase 3 — Hooks de ciclo de vida, mapa e statusline

- [x] **T9** — Implementar `musteltail map` (`git ls-files` + fallback walk + extração multi-linguagem com budget `MUSTELTAIL_MAP_CHARS`)
  - Depende de: T5
  - Paralelizável com: T11, T12
  - Concluído quando: testes em repo temporário validam priorização de pastas compartilhadas (`util`/`lib`/`service`/`core`/etc.), ignorar testes/gerados/`target`/`node_modules`, respeito ao budget de caracteres e fallback quando não é repo Git
  - Arquivos: `src/hooks/mod.rs`, `src/hooks/map.rs`

- [x] **T10** — Implementar `musteltail activate` (`SessionStart`, preservação em `compact`, leitura de stdin UTF-8 com timeout fail-open 1 s, inclusão interna do `map` e setup/cópia da statusline no Claude Code)
  - Depende de: T6, T7, T8, T9
  - Paralelizável com: T11, T12
  - Concluído quando: testes cobrem modo `off` silencioso, preservação de nível em `source: "compact"`, chunks UTF-8 divididos, timeout de stdin sem travar, ausência de `map` em modo `review`/`MUSTELTAIL_MAP=0` e detecção de `statusLine` ausente ou quebrada sem vazar metacaracteres
  - Arquivos: `src/hooks/activate.rs`

- [x] **T11** — Implementar `musteltail mode-tracker` (`UserPromptSubmit`, `/musteltail [lite|full|ultra|off|default]`, comando vazio, frases de desativação exatas e saída para Claude Code, Codex e Copilot)
  - Depende de: T6, T7, T8
  - Paralelizável com: T9, T10, T12
  - Concluído quando: testes cobrem todos os comandos `/musteltail`, comando vazio (liga no padrão ou reporta nível atual), frases de desativação exatas (`stop musteltail` / `normal mode`, sem falso positivo em frases comuns), `default` persistindo em `config.json`, comportamento específico de Codex e Copilot e timeout de stdin 1 s
  - Arquivos: `src/hooks/mode_tracker.rs`

- [x] **T12** — Implementar `musteltail subagent` (`SubagentStart` com filtro `MUSTELTAIL_SUBAGENT_MATCHER` via regex linear O(n))
  - Depende de: T7, T8
  - Paralelizável com: T9, T10, T11
  - Concluído quando: testes cobrem modo inativo (nada emitido), caminho rápido sem stdin quando matcher não está definido, match/no-match case-insensitive, fail-open em regex inválida ou JSON corrompido, e execução instantânea em padrão de backtracking catastrófico `(a+)+$`
  - Arquivos: `src/hooks/subagent.rs`

- [x] **T13** — Implementar `musteltail statusline` (badge ANSI cross-platform) e conectar `activate`, `mode-tracker`, `subagent`, `map` e `statusline` no `src/hooks/mod.rs` e `src/main.rs`
  - Depende de: T6, T10, T11, T12
  - Paralelizável com: —
  - Concluído quando: `statusline` exibe `[MUSTELTAIL]`/`[MUSTELTAIL:ULTRA]` com códigos ANSI esperados e sai vazio quando a flag não existe; `musteltail --help` lista todos os 5 subcomandos e `cargo test` passa
  - Arquivos: `src/hooks/statusline.rs`, `src/hooks/mod.rs`, `src/main.rs`

### Fase 4 — Utilitários, manifests e adaptadores dos 7 ecossistemas

- [x] **T14** — Implementar `musteltail uninstall` (remoção segura das flags de Claude Code e OpenCode, `config.json`, cópias/estado e apenas do segmento próprio de `statusLine` em `~/.claude/settings.json` preservando outros comandos) e registrar em `src/tools/mod.rs` e `src/main.rs`
  - Depende de: T6
  - Paralelizável com: T15
  - Concluído quando: testes validam remoção segura de flags/config/statusline e apenas do segmento próprio em `settings.json` (preservando statuslines de outros plugins e avisando em JSON malformado); `cargo test` passa
  - Arquivos: `src/tools/uninstall.rs`, `src/tools/mod.rs`, `src/main.rs`

- [x] **T15** — Portar `hooks/claude-codex-hooks.json` e `hooks/copilot-hooks.json` invocando `musteltail`, e os manifests dos 7 ecossistemas (`D9`, `D11`, `D12`, `D13`)
  - Depende de: T1, T2, T3, T13
  - Paralelizável com: T14
  - Concluído quando: os 2 arquivos `hooks/*.json` (sem `hooks/hooks.json` na raiz para não interferir no Gemini CLI) e todos os manifests (incluindo `plugin.yaml` do Hermes Agent com `name: musteltail`, `provides_hooks`, `provides_commands` e `provides_skills`) existem com JSON/YAML válido, sem invocar `node -e` nos hooks e com versão idêntica à de `Cargo.toml`
  - Arquivos: `hooks/claude-codex-hooks.json`, `hooks/copilot-hooks.json`, `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`, `.codex-plugin/plugin.json`, `.github/plugin/plugin.json`, `.github/plugin/marketplace.json`, `.agents/plugins/marketplace.json`, `gemini-extension.json`, `plugin.json`, `plugin.yaml`, `opencode.json`, `package.json`

- [x] **T16** — Implementar `musteltail check-versions` validando consistência de semver entre `Cargo.toml`, `.claude-plugin/plugin.json`, `.codex-plugin/plugin.json`, `.github/plugin/plugin.json`, `gemini-extension.json`, `package.json`, `plugin.yaml` (campo `version: X.Y.Z`) e tag de release (`GITHUB_REF_TYPE=tag`), conectando em `src/tools/mod.rs` e `src/main.rs`
  - Depende de: T15
  - Paralelizável com: T17
  - Concluído quando: `cargo run -- check-versions` retorna código 0 no estado atual e testes unitários confirmam falha em divergência de versão, semver não-fixada ou tag divergente
  - Arquivos: `src/tools/check_versions.rs`, `src/tools/mod.rs`, `src/main.rs`

- [x] **T17** — Portar os adaptadores finos *in-process* do OpenCode (`.opencode/plugins/`) e do Hermes Agent (`__init__.py`, Python stdlib) delegando lógica de configuração/instruções ao CLI `musteltail` sem `shell=True` (com fallback seguro), e escrever `INSTALL.md` e `docs/agent-portability.md` cobrindo os 7 ecossistemas alvo
  - Depende de: T13, T15
  - Paralelizável com: T16
  - Concluído quando: `.opencode/plugins/{index.js,musteltail-frontmatter.cjs,musteltail.mjs}` e `__init__.py` existem sem duplicar a lógica Rust, têm checagem sintática verde, e `INSTALL.md` + `docs/agent-portability.md` documentam Claude Code, Codex, OpenCode, `.agents`, GitHub Copilot, Antigravity/Gemini e Hermes Agent usando `musteltail`
  - Arquivos: `.opencode/plugins/index.js`, `.opencode/plugins/musteltail-frontmatter.cjs`, `.opencode/plugins/musteltail.mjs`, `__init__.py`, `INSTALL.md`, `docs/agent-portability.md`

### Fase 5 — Testes de regressão, CI, releases e fechamento

- [x] **T18** — Portar e ampliar testes de integração Rust em `tests/` cobrindo UTF-8 em chunks, escrita atômica, manifests dos 7 ecossistemas (incluindo `plugin.yaml` e smoke/checagem do adaptador Hermes), cópias de regras, comandos, `uninstall`, `map`, `subagent`, `activate` e `mode-tracker`
  - Depende de: T14, T16, T17
  - Paralelizável com: T19, T20
  - Concluído quando: `cargo test` executa todos os testes unitários e de integração sem falhas
  - Arquivos: `tests/*.rs`

- [x] **T19** — Criar `.github/workflows/ci.yml` (Linux + Windows, Actions pinadas por SHA de 40 caracteres, `permissions: contents: read`)
  - Depende de: T16
  - Paralelizável com: T18
  - Concluído quando: workflow YAML válido executa `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo run -- check-rule-copies` e `cargo run -- check-versions`, sem `pull_request_target` nem permissões `write`
  - Arquivos: `.github/workflows/ci.yml`

- [x] **T20** — Criar `.github/workflows/release.yml` para compilar e publicar binários pré-compilados (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64`, `windows-x86_64`) com arquivo `SHA256SUMS` em tags `v*`
  - Depende de: T19
  - Paralelizável com: T18
  - Concluído quando: workflow YAML válido com Actions pinadas em SHA de 40 chars, permissões mínimas (`contents: read` global e `contents: write` restrito ao job de publicação da release), validação prévia de `check-versions` contra a tag e geração de `SHA256SUMS` para todos os artefatos
  - Arquivos: `.github/workflows/release.yml`

- [x] **T21** — Atualizar `UPSTREAM.md` e `README.md` refletindo o porte concluído para os 7 ecossistemas, binários pré-compilados e a rotina de manutenção contínua
  - Depende de: T18, T19, T20
  - Paralelizável com: —
  - Concluído quando: `UPSTREAM.md` move todos os itens concluídos para `Portado` (registrando explicitamente o que permanece ignorado/adiado) e `README.md` documenta download/verificação dos binários pré-compilados via `SHA256SUMS`, instalação local via `cargo install --path .`, todos os subcomandos e o ciclo de revisão do upstream
  - Arquivos: `UPSTREAM.md`, `README.md`

---

## 6. Estratégia de Verificação

- **Build:** `cargo build --release` — sem erros nem warnings.
- **Testes:** `cargo test` — todos os testes unitários e de integração verdes.
- **Lint:** `cargo clippy --all-targets -- -D warnings` — zero avisos.
- **Consistência de regras e versões:**
  - `cargo run -- check-rule-copies` — exit 0.
  - `cargo run -- check-versions` — exit 0.
- **Auditoria do upstream:** `cargo run -- upstream-review --no-fetch` — exit 0 sem alterações na working tree.
- **Grep de resíduos e segurança:**
  - `grep -rn "shell: true" src/` deve retornar zero.
  - `grep -rn "node -e" hooks/` deve retornar zero.
  - `grep -rn "uses:" .github/workflows/*.yml` — todas as Actions não-locais (em `ci.yml` e `release.yml`) devem estar pinadas em SHA de 40 caracteres hexadecimais.
- **Smoke manual:**
  - `musteltail --help` lista todos os subcomandos.
  - `printf '{"source":"startup"}' | musteltail activate` emite as instruções esperadas (testar com `CLAUDE_CONFIG_DIR` e `XDG_CONFIG_HOME` em pasta temporária para não sujar a config real).
  - `printf '{"prompt":"/musteltail ultra"}' | musteltail mode-tracker` atualiza a flag temporária e confirma a troca de nível.
  - `musteltail statusline` (com `CLAUDE_CONFIG_DIR` apontando para a pasta temporária) exibe `[MUSTELTAIL:ULTRA]` com ANSI correto.

> O agente só marca o plano como `concluído` após **todas** as verificações
> passarem. Se algo falhar, registrar na seção 9 e tentar correção antes de
> devolver ao usuário.

---

## 7. Riscos e Mitigação

| Risco | Prob | Impacto | Mitigação |
|-------|------|---------|-----------|
| Wrapper PowerShell do Claude Code no Windows segurar stdin aberto sem EOF (`#443`/`#790`) | média | alto | Leitura de stdin em thread dedicada com timeout *fail-open* de 1 s (saindo imediatamente ao EOF) e testes em Linux + Windows no CI |
| Perda de permissões/ACLs ou rompimento de hardlink ao atualizar `config.json` | baixa | alto | Escrita atômica em arquivo temporário no mesmo diretório, preservação explícita de modo/ownership/ACL e recusa em `nlink > 1` (espelhando `#1623`) |
| `musteltail` ausente do `PATH` não-interativo usado por IDEs/hosts | média | médio | Documentar instalação em `~/.cargo/bin` e caminho no `PATH` no `INSTALL.md` junto ao download de releases (`D11`) |
| Crescimento de dependências transitivas ao adicionar crates | baixa | médio | Restringir `Cargo.toml` apenas a `serde`, `serde_json` e `regex` (`D10`) e revisar `Cargo.lock` em todo commit que alterar dependências |
| Conflito se o Ponytail original e o MustelTail forem instalados simultaneamente | baixa | baixo | Mitigado por `D9`: namespace próprio (`musteltail`, `/musteltail`, `MUSTELTAIL_*`, `~/.config/musteltail/`) |
| Integridade/adulteração de binários pré-compilados | baixa | alto | Build limpo via GitHub Actions com Actions pinadas em SHA de 40 chars + arquivo `SHA256SUMS` verificado na instalação (`D11`) |

---

## 8. Questões em Aberto

Itens **não decididos**. O agente **não adivinha**: ou resolve com info do
codebase, ou pergunta ao usuário, ou deixa explícito no entregável.

- [x] **Q1** *(resolvida → `D9`)* — Migrar integralmente para namespace **MustelTail** (`/musteltail`, `MUSTELTAIL_*`, `~/.config/musteltail/`).
- [x] **Q2** *(resolvida → `D10`)* — Aprovadas `serde`, `serde_json` e `regex` para as Fases 2–5.
- [x] **Q3** *(resolvida → `D11`)* — Distribuir binários pré-compilados em GitHub Releases com `SHA256SUMS` (além de `cargo install --path .`).
- [x] **Q4** *(resolvida → `D12`)* — Funcionalidade **Band & Board** (incluindo webhook) removida do plano de migração.

Nenhuma questão em aberto — plano pronto para execução via `/mustel-apply`.

---

## 9. Log de Execução

Append-only. O agente registra cada avanço relevante (início, conclusão,
bloqueio, paralelização, falhas). Mantém o "Atualizado em" sincronizado.

- `[2026-12-25 17:40]` Plano criado em status `rascunho` com base no commit upstream `c01848810e995f356b91dfcf5d1d24fa8c5dda67` (`v5.4.0` + 4 commits). Aguardando respostas a Q1–Q4 antes de executar via `/mustel-apply`.
- `[2026-12-25 17:48]` `Q1` (`D9`: migração integral para `musteltail`), `Q2` (`D10`: `serde` + `serde_json` + `regex`) e `Q3` (`D11`: binários pré-compilados em releases + `T28`) resolvidas pelo usuário. Apenas `Q4` (webhook do Band) segue em aberto.
- `[2026-12-25 17:52]` `Q4` resolvida (`D12`): Band, Board e webhook removidos do escopo de migração. Plano enxugado para 6 fases e 24 tarefas (`T1`–`T24`), sem questões em aberto.
- `[2026-12-25 17:55]` `D13` adicionada: compatibilidade inicial restrita a Claude Code, Codex, OpenCode, `.agents`, GitHub (Copilot + CLI) e Antigravity/Gemini. Demais hosts (Cursor, OpenClaw, Pi, Hermes, Qoder, CodeBuddy, Devin, Grok, Kimi, Windsurf, Cline, Kiro) adiados; plano enxugado para 5 fases e 21 tarefas (`T1`–`T21`).
- `[2026-12-25 17:58]` `D13` atualizada: Hermes Agent (`plugin.yaml` + adaptador fino `__init__.py` em Python stdlib) incluído no escopo inicial (agora 7 ecossistemas, mantendo 5 fases e 21 tarefas `T1`–`T21`).
- `[2026-12-25 18:00]` Execução iniciada (`/goal implemente agora`).
- `[2026-12-25 18:03]` T1–T4 concluídas (Fase 1) — `AGENTS.md`, 7 skills, `skills/plugin.json`, 2 cópias de regras, 14 comandos slash e `musteltail check-rule-copies` implementados (0 crates novas). `check-rule-copies`, `cargo test` (14/14) e `clippy` verdes.
- `[2026-12-25 18:07]` T5–T13 concluídas (Fases 2 e 3) — `serde`, `serde_json` e `regex` adicionadas (`D10`, 15 pacotes no lockfile); `src/core/{sha256,config,instructions,runtime}.rs` e `src/hooks/{map,activate,mode_tracker,subagent,statusline}.rs` implementados e ligados ao `src/main.rs`. `cargo test` (33/33) verde; único aviso do clippy é `opencode_dir`, consumido por `T14`.
- `[2026-12-25 18:10]` T14–T17 concluídas (Fase 4) — `uninstall`, `check-versions`, `hooks/*.json`, manifests dos 7 ecossistemas, adaptadores finos OpenCode (`.opencode/plugins/`) e Hermes (`__init__.py`), `INSTALL.md` e `docs/agent-portability.md`. Corrigido look-ahead em regex de `uninstall.rs`. `check-versions` (7/7 em `0.1.0`), `check-rule-copies`, `cargo test` (37/37), `clippy`, `node --check` e `py_compile` verdes.
- `[2026-12-25 18:14]` T18–T21 concluídas (Fase 5) — `tests/cli_hooks.rs`, `tests/repo_integrity.rs`, `.github/workflows/ci.yml`, `.github/workflows/release.yml` (Actions pinadas em SHAs reais de 40 caracteres + `SHA256SUMS`), `UPSTREAM.md` e `README.md`.
- `[2026-12-25 18:14]` Plano concluído — todas as verificações da Seção 6 passaram (`cargo build --release` 3,4 MB, `cargo test` 45/45, `cargo clippy --all-targets -- -D warnings` 0 avisos, `check-rule-copies` ok, `check-versions` ok, `upstream-review --no-fetch` ok, greps de segurança zerados, `node --check`, `py_compile` e smoke tests isolados ok).
- `[2026-12-25 18:15]` Polimento final para binários standalone (`D11`): `skills/musteltail/SKILL.md` embutido via `include_str!` em `fallback_instructions` (`src/core/instructions.rs`) eliminando prose duplicada e garantindo filtragem exata de `lite`/`full`/`ultra` fora de um checkout; removida chave `ext` não utilizada da matriz de `.github/workflows/release.yml`.
