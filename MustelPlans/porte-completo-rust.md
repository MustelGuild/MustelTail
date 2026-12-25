# Plano — Porte completo do Ponytail em Rust (`musteltail`)

> **Status:** rascunho
> **Criado em:** 2026-12-25
> **Atualizado em:** 2026-12-25
> **Complexidade:** alta
> **Depende de (outros planos):** nenhum

---

## 1. Visão Geral

O **MustelTail** é um projeto de hobby mantido por **Filiphe Vilar Figueiredo** a partir do projeto open source [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) (licença MIT, commit base revisado `c01848810e995f356b91dfcf5d1d24fa8c5dda67`, equivalente a `v5.4.0` + 4 commits). A fundação já está concluída: licença MIT preservando ambos os avisos de copyright (`LICENSE`), `README.md` com créditos e contexto de hobby, rastreamento manual em `UPSTREAM.md`, remoto `upstream` bloqueado para push/tags, espelho *bare* SHA-1 isolado em `.upstream/ponytail.git` (mantendo o `MustelTail` em SHA-256) e o CLI único `musteltail` em Rust (edition 2024, 0 crates externas) com o subcomando `upstream-review` e 12 testes passando.

Este plano organiza o **porte completo** das funcionalidades do Ponytail para dentro do mesmo binário CLI `musteltail`, substituindo Node.js, bash e PowerShell nos hooks, mapa de codebase, statusline, scripts utilitários e importador/ledger/threads do Band, mantendo suporte a todos os hosts (incluindo adaptadores finos *in-process* apenas onde o runtime do host exige JS/TSX/Python). O valor esperado é ter um único executável nativo, rápido, auditável e com superfície mínima de *supply chain*, atualizado apenas por revisão manual via `musteltail upstream-review`.

---

## 2. Escopo

**Inclui:**
- Base declarativa: `AGENTS.md`, 7 skills (`skills/musteltail*/SKILL.md` + `skills/plugin.json`), 7 cópias sincronizadas de regras (`.cursor/rules/musteltail.mdc`, `.windsurf/rules/musteltail.md`, `.clinerules/musteltail.md`, `.agents/rules/musteltail.md`, `.qoder/rules/musteltail.md`, `.github/copilot-instructions.md`, `.kiro/steering/musteltail.md`), `commands/musteltail*.toml`, `.opencode/command/musteltail*.md` e `.openclaw/skills/musteltail*/SKILL.md`.
- Núcleo compartilhado em Rust (`src/core/{config,instructions,runtime,sha256,time}.rs`).
- Hooks de ciclo de vida, mapa e statusline como subcomandos Rust (`activate`, `mode-tracker`, `subagent`, `map`, `statusline`).
- Scripts utilitários como subcomandos Rust (`check-rule-copies`, `check-versions`, `build-openclaw-skills`, `publish-openclaw-skills`, `cursor-hooks`, `uninstall`).
- Manifests de todos os agentes/hosts e adaptadores finos *in-process* (`.opencode/plugins/`, `pi-extension/`, `__init__.py`).
- Módulo Band & Board do Claude Code: `ledger`, `band-import` e `band-threads` em Rust + UI fina `hooks/band/register.tsx` e módulos auxiliares delegando persistência/importação ao CLI `musteltail`.
- Documentação de instalação e portabilidade (`INSTALL.md`, `docs/agent-portability.md`, `docs/cursor-hooks.md`).
- Suíte de testes de integração Rust em `tests/`, CI próprio em `.github/workflows/ci.yml`, workflow de release com binários pré-compilados em `.github/workflows/release.yml` (+ `SHA256SUMS`) e atualização de `UPSTREAM.md` e `README.md`.

**Exclui explicitamente:**
- `git merge`, `git rebase`, `git pull` ou `git checkout` automático a partir do `upstream`.
- Instalação ou execução direta de scripts/dependências vindos do repositório original sem revisão e reescrita prévia.
- `.github/workflows/publish.yml` voltado à publicação do pacote npm `@dietrichgebert/ponytail`.
- Banners promocionais, patrocinadores, badges Trendshift/waitlist e `benchmarks/results/*` históricos do repositório original.
- Reescrita dos runtimes JS/TSX/Python exigidos *in-process* por hosts específicos (OpenCode, Pi/omp, Hermes, Band UI do Claude Code) — estes permanecem como adaptadores finos.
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
| D4 | Organização dos binários | CLI único `musteltail` com subcomandos (sem workspace com múltiplos binários) | Preferência explícita do usuário; simplifica build, instalação e invocação nos manifests |
| D5 | Escopo de hosts e recursos | Porte completo de todos os hosts/agentes, incluindo Band & Board do Claude Code | Preferência explícita do usuário por paridade funcional completa |
| D6 | Dependências Rust | Mínimo possível, justificadas uma a uma e aprovadas antes de entrar no `Cargo.toml`; manter `upstream-review`, `sha256` (FIPS 180-4) e calendário civil em `std` puro | Reduzir superfície de *supply chain* e tempo de build |
| D7 | Postura de segurança | Sem `shell: true` em spawns, regex linear O(n) no lugar de `vm.runInNewContext`, `core.hooksPath=/dev/null` ao inspecionar upstream, escrita atômica preservando permissões/ACLs | Eliminar ReDoS, injeção de shell e perda/corrupção de configuração |
| D8 | Processo de trabalho | Commits pequenos e claros por tarefa; atualizar `UPSTREAM.md` ao concluir blocos portados; não adivinhar questões em aberto da Seção 8 | Manter histórico auditável e respeitar decisões pendentes do usuário |
| D9 | Nomenclatura (`Q1`) | Migrar integralmente para **MustelTail** (`/musteltail`, `/musteltail-*`, `MUSTELTAIL_*`, `~/.config/musteltail/`, `.musteltail-active`, `musteltail-modes/`, `.musteltail-band`, skills/comandos/regras `musteltail*`) | Evita colisão caso o Ponytail original e o MustelTail coexistam na mesma máquina e reflete a identidade própria do projeto |
| D10 | Dependências Rust (`Q2`) | Aprovadas `serde`, `serde_json` e `regex` para as Fases 2–6 (`upstream-review`, `sha256` FIPS 180-4 e `time` civil seguem em `std` puro) | Edição segura de JSON sem perda de campos, streaming de JSONL grande e regex linear O(n) sem ReDoS com superfície mínima |
| D11 | Distribuição do binário (`Q3`) | Binários pré-compilados via GitHub Releases (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64`, `windows-x86_64`) com `SHA256SUMS`, mantendo `cargo install --path .` como opção local; `hooks/*.json` invocam `musteltail` | Permite instalar sem compilar Rust na máquina alvo, mantendo verificação de integridade por hash |

---

## 4. Arquitetura / Design

### Visão geral do CLI único `musteltail` e adaptadores

```
                        +-------------------------------------+
                        |       Hosts / Agentes de IA         |
                        |  Claude Code, Codex, Copilot,       |
                        |  Cursor, Qoder, CodeBuddy, Gemini,  |
                        |  Antigravity, Devin, Grok, Kimi,    |
                        |  Kilo, OpenCode, Pi/omp, Hermes,    |
                        |  OpenClaw, Windsurf, Cline, Kiro... |
                        +------------------+------------------+
                                           |
             +-----------------------------+-----------------------------+
             |                                                           |
   [Declarativos / Manifests]                                [Adaptadores finos]
   - AGENTS.md + 7 cópias                                    - hooks/band/register.tsx
   - skills/*/SKILL.md                                       - .opencode/plugins/
   - commands/*.toml / .opencode/command/*.md                - pi-extension/
   - hooks/*.json + .*-plugin/ + plugin.{json,yaml}          - __init__.py (Hermes)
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
                     |  tools: check-rule-copies, check-versions|
                     |         build-openclaw-skills,           |
                     |         publish-openclaw-skills,         |
                     |         cursor-hooks, uninstall          |
                     |  band:  ledger, band-import, band-threads|
                     +---------------------+--------------------+
                                           |
                                           v
                     +------------------------------------------+
                     |               src/core/                  |
                     |  config | instructions | runtime         |
                     |  sha256 | time                           |
                     +------------------------------------------+
```

### Fluxo dos hooks de ciclo de vida

```
Evento do host (SessionStart / UserPromptSubmit / SubagentStart / PreToolUse)
       |
       v
stdin UTF-8 (leitura em chunks com timeout fail-open de 1 s — nunca trava o host)
       |
       v
core::runtime (detecta host + resolve flag por projeto via SHA-256 + flag global)
       |
       +--> core::config (env > XDG/%APPDATA%/config.json > default 'full';
       |                  leitura O_NOFOLLOW/O_NONBLOCK 64B; escrita atômica)
       |
       +--> core::instructions (filtra SKILL.md por nível ou fallback embutido)
       |
       +--> hooks::map (apenas no activate, com budget de caracteres)
       |
       v
stdout JSON moldado para o host (Claude, Codex, Copilot, Cursor, Qoder, CodeBuddy)
```

### Tipos / arquivos novos

**Núcleo compartilhado (`src/core/`):**
- `src/core/mod.rs` — reexports do núcleo compartilhado.
- `src/core/sha256.rs` — SHA-256 FIPS 180-4 em `std` puro (chaves por projeto e receipts de importação).
- `src/core/time.rs` — conversão epoch ↔ ISO-8601 / calendário civil em `std` puro (timestamps e métricas).
- `src/core/config.rs` — precedência de modo, `quietStartup`, `hideStatus`, `is_shell_safe`, `is_deactivation_command`, leitura segura de flags e escrita atômica preservando permissões/ACLs.
- `src/core/instructions.rs` — filtro do corpo de `SKILL.md` por nível (`lite`/`full`/`ultra`) e fallback embutido.
- `src/core/runtime.rs` — detecção de host, estado por projeto/global, aviso de regra do Cursor e formatação JSON de stdout por host.

**Hooks, mapa e statusline (`src/hooks/`):**
- `src/hooks/mod.rs` — dispatcher dos subcomandos de hook.
- `src/hooks/map.rs` — `musteltail map` (`git ls-files` + fallback walk + extração multi-linguagem com budget).
- `src/hooks/activate.rs` — `musteltail activate` (`SessionStart`, preservação em `compact`, `map`, setup/cópia do statusline).
- `src/hooks/mode_tracker.rs` — `musteltail mode-tracker` (`UserPromptSubmit`, troca de nível, `default`, `band`, `band import`, Cursor/Qoder).
- `src/hooks/subagent.rs` — `musteltail subagent` (`SubagentStart`/`PreToolUse`, `PONYTAIL_SUBAGENT_MATCHER` via regex linear).
- `src/hooks/statusline.rs` — `musteltail statusline` (badge ANSI cross-platform).

**Utilitários (`src/tools/`):**
- `src/tools/mod.rs` — dispatcher dos subcomandos utilitários.
- `src/tools/check_rule_copies.rs` — `musteltail check-rule-copies`.
- `src/tools/check_versions.rs` — `musteltail check-versions`.
- `src/tools/openclaw.rs` — `musteltail build-openclaw-skills` e `musteltail publish-openclaw-skills`.
- `src/tools/cursor_hooks.rs` — `musteltail cursor-hooks install|uninstall [--project]`.
- `src/tools/uninstall.rs` — `musteltail uninstall`.

**Band & Board (`src/band/`):**
- `src/band/mod.rs` — dispatcher dos subcomandos do Band.
- `src/band/ledger.rs` — `musteltail ledger` (lock concorrente, validação de PID/start-time, CSV atômico, migração entre projetos).
- `src/band/import.rs` — `musteltail band-import` (streaming JSONL 500 MB+, preços, deduplicação de forks/worktrees, receipts SHA-256).
- `src/band/threads.rs` — `musteltail band-threads` (indexação de chats, side-chats, subagentes e Claude Desktop).

**Declarativos, manifests e adaptadores finos:**
- `AGENTS.md`, `skills/plugin.json`, `skills/musteltail*/SKILL.md` (7 skills).
- `.cursor/rules/musteltail.mdc`, `.windsurf/rules/musteltail.md`, `.clinerules/musteltail.md`, `.agents/rules/musteltail.md`, `.qoder/rules/musteltail.md`, `.github/copilot-instructions.md`, `.kiro/steering/musteltail.md`.
- `commands/musteltail*.toml` (7 arquivos), `.opencode/command/musteltail*.md` (7 arquivos), `.openclaw/skills/musteltail*/SKILL.md` (7 arquivos gerados).
- `hooks/{claude-codex-hooks,claude-band,copilot-hooks,cursor-hooks,qoder-hooks}.json`.
- `.claude-plugin/{plugin,marketplace}.json`, `.codex-plugin/plugin.json`, `.devin-plugin/plugin.json`, `.github/plugin/{plugin,marketplace}.json`, `.grok-plugin/marketplace.json`, `.kimi-plugin/plugin.json`, `.qoder-plugin/plugin.json`, `.agents/plugins/marketplace.json`, `gemini-extension.json`, `plugin.json`, `plugin.yaml`, `opencode.json`, `package.json`.
- `.opencode/plugins/{index.js,musteltail-frontmatter.cjs,musteltail.mjs}`, `pi-extension/{package.json,index.js}`, `__init__.py`.
- `hooks/band/{register.tsx,board.ts,metrics.ts,rows.mjs,navigation.mjs,definition-search.mjs,logo.ts,types.d.ts}`.

**Documentação, testes e CI:**
- `INSTALL.md`, `docs/agent-portability.md`, `docs/cursor-hooks.md`.
- `tests/` — suíte de integração Rust cobrindo equivalentes dos 27 arquivos de teste do upstream.
- `.github/workflows/ci.yml` — CI Linux + Windows com Actions pinadas por SHA e `permissions: contents: read`.
- `.github/workflows/release.yml` — build e publicação de binários pré-compilados com `SHA256SUMS` em tags `v*`.

### Mudanças em tipos existentes
- `Cargo.toml` e `Cargo.lock` — adicionar apenas as crates aprovadas em Q2 (se aprovadas) e manter versão sincronizada com os manifests.
- `src/main.rs` — registrar os novos módulos (`core`, `hooks`, `tools`, `band`) e seus subcomandos no dispatcher e no texto de `--help`.
- `UPSTREAM.md` — atualizar itens em `Portado` e `Histórico de revisões` à medida que os blocos forem concluídos.
- `README.md` — atualizar `Estado atual` e `Como usar` com os subcomandos finais e instalação via `cargo install --path .`.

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

### Fase 1 — Base declarativa e validadores

- [ ] **T1** — Portar `AGENTS.md`, as 7 skills (`skills/musteltail*/SKILL.md`) e `skills/plugin.json` seguindo `D9`
  - Depende de: —
  - Paralelizável com: T5
  - Concluído quando: `AGENTS.md`, `skills/plugin.json` e as 7 pastas em `skills/` existem, revisados sem links promocionais/badges do upstream indevidos e com nomenclatura integralmente migrada para `musteltail` (`D9`)
  - Arquivos: `AGENTS.md`, `skills/plugin.json`, `skills/musteltail/SKILL.md`, `skills/musteltail-audit/SKILL.md`, `skills/musteltail-debt/SKILL.md`, `skills/musteltail-gain/SKILL.md`, `skills/musteltail-help/SKILL.md`, `skills/musteltail-review/SKILL.md`, `skills/musteltail-task-to-pr/SKILL.md`

- [ ] **T2** — Portar as 7 cópias sincronizadas de regras para outros agentes
  - Depende de: T1
  - Paralelizável com: T3, T5
  - Concluído quando: todos os 7 arquivos existem e têm corpo idêntico ao corpo canônico de `AGENTS.md` (desconsiderando apenas frontmatter específico do host)
  - Arquivos: `.cursor/rules/musteltail.mdc`, `.windsurf/rules/musteltail.md`, `.clinerules/musteltail.md`, `.agents/rules/musteltail.md`, `.qoder/rules/musteltail.md`, `.github/copilot-instructions.md`, `.kiro/steering/musteltail.md`

- [ ] **T3** — Portar os comandos slash (`commands/musteltail*.toml` e `.opencode/command/musteltail*.md`)
  - Depende de: T1
  - Paralelizável com: T2, T5
  - Concluído quando: os 7 arquivos `.toml` e os 7 arquivos `.md` existem com sintaxe válida e nomenclatura `musteltail` (`D9`)
  - Arquivos: `commands/musteltail*.toml`, `.opencode/command/musteltail*.md`

- [ ] **T4** — Implementar `musteltail check-rule-copies` e `musteltail build-openclaw-skills` (0 crates novas), gerar `.openclaw/skills/musteltail*/` e registrar no `src/main.rs`
  - Depende de: T1, T2
  - Paralelizável com: T3, T5
  - Concluído quando: `cargo run -- check-rule-copies` retorna código 0 (e falha com teste unitário ao detectar drift ou invariante ausente), `cargo run -- build-openclaw-skills` gera as 7 skills em `.openclaw/skills/musteltail*/` com `description` ≤ 160 chars em linha única, e `cargo test` passa
  - Arquivos: `src/tools/mod.rs`, `src/tools/check_rule_copies.rs`, `src/tools/openclaw.rs`, `src/main.rs`, `.openclaw/skills/musteltail*/SKILL.md`

### Fase 2 — Núcleo compartilhado em Rust (`src/core/`)

- [ ] **T5** — Adicionar `serde`, `serde_json` e `regex` ao `Cargo.toml` (`D10`) e implementar `src/core/sha256.rs` e `src/core/time.rs` em `std` puro
  - Depende de: —
  - Paralelizável com: T1, T2, T3, T4
  - Concluído quando: `Cargo.toml` contém apenas `serde`, `serde_json` e `regex`, `src/core/sha256.rs` passa nos vetores de teste NIST (`""`, `"abc"`, mensagem longa), `src/core/time.rs` converte epoch ↔ ISO-8601 corretamente (incluindo anos bissextos), e `cargo test` e `cargo clippy --all-targets -- -D warnings` passam
  - Arquivos: `Cargo.toml`, `Cargo.lock`, `src/core/mod.rs`, `src/core/sha256.rs`, `src/core/time.rs`

- [ ] **T6** — Implementar `src/core/config.rs` (resolução de modo/opções `MUSTELTAIL_*` e `~/.config/musteltail/`, leitura segura de flags e escrita atômica preservando permissões/ACLs)
  - Depende de: T5
  - Paralelizável com: T7
  - Concluído quando: testes unitários cobrem precedência (`MUSTELTAIL_DEFAULT_MODE` → XDG/`%APPDATA%` `musteltail/config.json` → `full`), `quietStartup`, `hideStatus`, `is_shell_safe`, `is_deactivation_command`, rejeição de symlink/arquivo > 64 bytes na leitura de flag, preservação de modo/dono e rejeição de hardlinks/JSON inválido na escrita atômica
  - Arquivos: `src/core/config.rs`, `src/core/mod.rs`

- [ ] **T7** — Implementar `src/core/instructions.rs` (filtro de `SKILL.md` por nível `lite`/`full`/`ultra` e fallback embutido)
  - Depende de: T1, T5
  - Paralelizável com: T6
  - Concluído quando: testes unitários confirmam que apenas linhas de tabela/exemplos com rótulo de modo são filtradas (regras normais começando com palavra de modo permanecem intactas), modo `review` emite aviso independente e fallback funciona se `SKILL.md` não existir
  - Arquivos: `src/core/instructions.rs`, `src/core/mod.rs`

- [ ] **T8** — Implementar `src/core/runtime.rs` (detecção de host, estado por projeto/global e saída JSON por host)
  - Depende de: T5, T6
  - Paralelizável com: —
  - Concluído quando: testes cobrem detecção e formato JSON exato para Claude Code, Codex, Copilot/VS Code Copilot, Cursor (incluindo aviso quando regra sempre-ativa existe), Qoder e CodeBuddy, além da chave por projeto via `sha256(normalized_project_dir)`
  - Arquivos: `src/core/runtime.rs`, `src/core/mod.rs`

### Fase 3 — Hooks de ciclo de vida, mapa e statusline

- [ ] **T9** — Implementar `musteltail map` (`git ls-files` + fallback walk + extração multi-linguagem com budget)
  - Depende de: T5
  - Paralelizável com: T11, T12
  - Concluído quando: testes em repo temporário validam priorização de pastas compartilhadas (`util`/`lib`/`service`/`core`/etc.), ignorar testes/gerados/`target`/`node_modules`, respeito ao budget de caracteres e fallback quando não é repo Git
  - Arquivos: `src/hooks/mod.rs`, `src/hooks/map.rs`

- [ ] **T10** — Implementar `musteltail activate` (`SessionStart`, `compact`, leitura de stdin UTF-8 com timeout fail-open 1 s, chamada interna ao `map` e setup/cópia da statusline)
  - Depende de: T6, T7, T8, T9
  - Paralelizável com: T11, T12
  - Concluído quando: testes cobrem modo `off` silencioso, preservação de nível em `source: "compact"`, chunks UTF-8 divididos, timeout de stdin sem travar, ausência de `map` em modo `review`/`MUSTELTAIL_MAP=0` e detecção de `statusLine` ausente ou quebrada sem vazar metacaracteres
  - Arquivos: `src/hooks/activate.rs`

- [ ] **T11** — Implementar `musteltail mode-tracker` (`UserPromptSubmit`, troca de nível, `default`, `band`, `band import`, desativação, Cursor e Qoder)
  - Depende de: T6, T7, T8
  - Paralelizável com: T9, T10, T12
  - Concluído quando: testes cobrem todos os comandos `/musteltail`, comando vazio (liga no padrão ou reporta nível atual), frases de desativação exatas (`stop musteltail` / `normal mode`, sem falso positivo em frases comuns), `default` persistindo em `config.json`, comportamento de Cursor com regra ativa, saída única JSON no Qoder e timeout de stdin 1 s; `band import` dispara `musteltail band-import` detached
  - Arquivos: `src/hooks/mode_tracker.rs`

- [ ] **T12** — Implementar `musteltail subagent` (`SubagentStart`/`PreToolUse` com filtro `MUSTELTAIL_SUBAGENT_MATCHER` via regex linear O(n))
  - Depende de: T7, T8
  - Paralelizável com: T9, T10, T11
  - Concluído quando: testes cobrem modo inativo (nada emitido), caminho rápido sem stdin quando matcher não está definido, match/no-match case-insensitive, fail-open em regex inválida ou JSON corrompido, e execução instantânea em padrão de backtracking catastrófico `(a+)+$`
  - Arquivos: `src/hooks/subagent.rs`

- [ ] **T13** — Implementar `musteltail statusline` (badge ANSI cross-platform) e conectar `activate`, `mode-tracker`, `subagent`, `map` e `statusline` no `src/hooks/mod.rs` e `src/main.rs`
  - Depende de: T6, T10, T11, T12
  - Paralelizável com: —
  - Concluído quando: `statusline` exibe `[MUSTELTAIL]`/`[MUSTELTAIL:ULTRA]` com códigos ANSI esperados e sai vazio quando a flag não existe; `musteltail --help` lista todos os 5 subcomandos e `cargo test` passa
  - Arquivos: `src/hooks/statusline.rs`, `src/hooks/mod.rs`, `src/main.rs`

### Fase 4 — Utilitários de instalação e manutenção

- [ ] **T14** — Implementar `musteltail cursor-hooks install|uninstall [--project]`
  - Depende de: T6
  - Paralelizável com: T16
  - Concluído quando: testes cobrem instalação idempotente, escopos user e `--project`, preservação de hooks de terceiros, recusa em JSON inválido sem alterar arquivo, rejeição de caminhos com metacaracteres via `is_shell_safe` e remoção do arquivo se ficar vazio
  - Arquivos: `src/tools/cursor_hooks.rs`

- [ ] **T15** — Implementar `musteltail uninstall` e registrar `cursor-hooks`, `uninstall` e `publish-openclaw-skills` em `src/tools/mod.rs` e `src/main.rs`
  - Depende de: T6, T14, T16
  - Paralelizável com: —
  - Concluído quando: testes validam remoção segura de flags/config/statusline/hooks do Cursor e apenas do segmento próprio em `settings.json` (preservando statuslines de outros plugins e avisando em JSON malformado); `cargo test` passa
  - Arquivos: `src/tools/uninstall.rs`, `src/tools/mod.rs`, `src/main.rs`

- [ ] **T16** — Implementar `musteltail publish-openclaw-skills [--dry-run]` sem `shell: true`
  - Depende de: T4
  - Paralelizável com: T14
  - Concluído quando: `--dry-run` imprime exatamente os argumentos que seriam passados a `clawhub` lendo a versão de `Cargo.toml`, sem invocar shell; teste unitário valida montagem de argumentos e slug/display name
  - Arquivos: `src/tools/openclaw.rs`

### Fase 5 — Manifests e adaptadores de todos os hosts

- [ ] **T17** — Portar `hooks/*.json` apontando para o binário `musteltail` e os manifests de todos os hosts (seguindo `D9` e `D11`)
  - Depende de: T1, T2, T3, T13
  - Paralelizável com: —
  - Concluído quando: todos os 5 arquivos `hooks/*.json` e todos os manifests de host existem com JSON/YAML válido, sem invocar `node -e` nos hooks e com versão idêntica à de `Cargo.toml`
  - Arquivos: `hooks/claude-codex-hooks.json`, `hooks/claude-band.json`, `hooks/copilot-hooks.json`, `hooks/cursor-hooks.json`, `hooks/qoder-hooks.json`, `.claude-plugin/*.json`, `.codex-plugin/plugin.json`, `.devin-plugin/plugin.json`, `.github/plugin/*.json`, `.grok-plugin/marketplace.json`, `.kimi-plugin/plugin.json`, `.qoder-plugin/plugin.json`, `.agents/plugins/marketplace.json`, `gemini-extension.json`, `plugin.json`, `plugin.yaml`, `opencode.json`, `package.json`

- [ ] **T18** — Implementar `musteltail check-versions` validando consistência de semver entre `Cargo.toml`, todos os manifests portados e tag de release (`GITHUB_REF_TYPE=tag`)
  - Depende de: T17
  - Paralelizável com: T19, T20
  - Concluído quando: `cargo run -- check-versions` retorna código 0 no estado atual e testes unitários confirmam falha em divergência de versão, semver não-fixada ou tag divergente
  - Arquivos: `src/tools/check_versions.rs`, `src/tools/mod.rs`, `src/main.rs`

- [ ] **T19** — Portar adaptadores finos *in-process* (OpenCode/Kilo, Pi/omp e Hermes Agent) delegando lógica de configuração/instruções ao CLI `musteltail`
  - Depende de: T13, T17
  - Paralelizável com: T18, T20
  - Concluído quando: `.opencode/plugins/`, `pi-extension/` e `__init__.py` existem, não duplicam a lógica de filtragem/configuração do Rust e têm checagem estática/testes básicos verdes
  - Arquivos: `.opencode/plugins/index.js`, `.opencode/plugins/musteltail-frontmatter.cjs`, `.opencode/plugins/musteltail.mjs`, `pi-extension/package.json`, `pi-extension/index.js`, `__init__.py`

- [ ] **T20** — Escrever documentação de instalação e portabilidade (`INSTALL.md`, `docs/agent-portability.md`, `docs/cursor-hooks.md`)
  - Depende de: T17
  - Paralelizável com: T18, T19
  - Concluído quando: todos os hosts suportados têm instruções claras usando `musteltail` (sem referências quebradas ao Node para hooks), com créditos ao Ponytail original
  - Arquivos: `INSTALL.md`, `docs/agent-portability.md`, `docs/cursor-hooks.md`

### Fase 6 — Band & Board do Claude Code

- [ ] **T21** — Implementar `musteltail ledger` (lock concorrente, verificação de PID/start-time cross-platform, escrita atômica de CSV e migração entre projetos)
  - Depende de: T5, T6
  - Paralelizável com: T14, T16
  - Concluído quando: testes de concorrência (múltiplas threads/processos) confirmam ausência de perda/corrupção de linhas CSV, recuperação de lock órfão, rejeição de ledger ilegível e preservação de permissões/linhas legadas ao mover projeto
  - Arquivos: `src/band/mod.rs`, `src/band/ledger.rs`

- [ ] **T22** — Implementar `musteltail band-import` (streaming JSONL de 500 MB+, precificação, deduplicação de forks/worktrees, receipts SHA-256 e contagem de subagentes)
  - Depende de: T5, T6, T21
  - Paralelizável com: —
  - Concluído quando: testes com fixtures JSONL validam parsing incremental sem carregar arquivo inteiro na memória, custo/tokens por modelo, deduplicação de forks e worktrees, receipts SHA-256 válidos, rejeição de receipts adulterados/circulares e preservação de subagentes em importação parcial
  - Arquivos: `src/band/import.rs`

- [ ] **T23** — Implementar `musteltail band-threads` (indexação de chats/side-chats/subagentes/Claude Desktop) e conectar `ledger`, `band-import` e `band-threads` em `src/band/mod.rs` e `src/main.rs`
  - Depende de: T21, T22
  - Paralelizável com: —
  - Concluído quando: testes validam agrupamento por chat, resolução de nome de projeto em logs legados, separação de runs de benchmark e `musteltail --help` lista os 3 subcomandos do Band
  - Arquivos: `src/band/threads.rs`, `src/band/mod.rs`, `src/main.rs`

- [ ] **T24** — Portar camada UI fina `hooks/band/` delegando `ledger`, `band-import` e `band-threads` ao `musteltail` (seguindo Q4 para o webhook)
  - Depende de: T17, T23, Q4 resolvida
  - Paralelizável com: —
  - Concluído quando: os 8 arquivos em `hooks/band/` existem, não reimplementam lock/import/threads em JS, respeitam a decisão Q4 (webhook desligado por padrão ou removido) e mantêm o cabeçalho CSV idêntico ao de `src/band/import.rs`
  - Arquivos: `hooks/band/register.tsx`, `hooks/band/board.ts`, `hooks/band/metrics.ts`, `hooks/band/rows.mjs`, `hooks/band/navigation.mjs`, `hooks/band/definition-search.mjs`, `hooks/band/logo.ts`, `hooks/band/types.d.ts`

### Fase 7 — Testes de regressão, CI próprio e fechamento

- [ ] **T25** — Portar e ampliar testes de integração Rust em `tests/` cobrindo os cenários críticos dos 27 arquivos de teste do upstream
  - Depende de: T15, T18, T19, T24
  - Paralelizável com: T26
  - Concluído quando: `cargo test` executa testes unitários e de integração cobrindo UTF-8 em chunks, escrita atômica, locks, forks/worktrees, manifests de todos os hosts, cópias de regras, comandos, `cursor-hooks`, `uninstall`, `map`, `subagent`, `activate` e `mode-tracker` sem falhas
  - Arquivos: `tests/*.rs`

- [ ] **T26** — Criar `.github/workflows/ci.yml` (Linux + Windows, Actions pinadas por SHA de 40 caracteres, `permissions: contents: read`)
  - Depende de: T18, T23
  - Paralelizável com: T25, T28
  - Concluído quando: workflow YAML válido executa `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo run -- check-rule-copies` e `cargo run -- check-versions`, sem `pull_request_target` nem permissões `write`
  - Arquivos: `.github/workflows/ci.yml`

- [ ] **T28** — Criar `.github/workflows/release.yml` para compilar e publicar binários pré-compilados (Linux x86_64/aarch64, macOS x86_64/aarch64, Windows x86_64) com arquivo `SHA256SUMS` em tags `v*`
  - Depende de: T26
  - Paralelizável com: T25
  - Concluído quando: workflow YAML válido com Actions pinadas em SHA de 40 chars, permissões mínimas (`contents: read` global e `contents: write` restrito ao job de publicação da release), validação prévia de `check-versions` contra a tag e geração de `SHA256SUMS` para todos os artefatos
  - Arquivos: `.github/workflows/release.yml`

- [ ] **T27** — Atualizar `UPSTREAM.md` e `README.md` refletindo o porte completo concluído, binários pré-compilados e a rotina de manutenção contínua
  - Depende de: T25, T26, T28
  - Paralelizável com: —
  - Concluído quando: `UPSTREAM.md` move todos os itens concluídos para `Portado` (registrando explicitamente o que permanece ignorado) e `README.md` documenta download/verificação dos binários pré-compilados via `SHA256SUMS`, instalação local via `cargo install --path .`, todos os subcomandos e o ciclo de revisão do upstream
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
| Band/Board muda com frequência no upstream (`hooks/ponytail-band-import.js`, `threads.js`, `ledger.js`) | alta | médio | Isolar toda a lógica em `src/band/` com testes de fixture; revisar diffs via `upstream-review` e portar apenas o que interessar |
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
- [x] **Q2** *(resolvida → `D10`)* — Aprovadas `serde`, `serde_json` e `regex` para as Fases 2–6.
- [x] **Q3** *(resolvida → `D11`)* — Distribuir binários pré-compilados em GitHub Releases com `SHA256SUMS` (além de `cargo install --path .`).
- [ ] **Q4** *(bloqueia T24)* — **Webhook opcional do Band:** manter o suporte opt-in (desligado por padrão, exigindo HTTPS ou localhost, nomes de tarefa desligados por padrão) ou remover completamente essa funcionalidade do seu fork?

---

## 9. Log de Execução

Append-only. O agente registra cada avanço relevante (início, conclusão,
bloqueio, paralelização, falhas). Mantém o "Atualizado em" sincronizado.

- `[2026-12-25 17:40]` Plano criado em status `rascunho` com base no commit upstream `c01848810e995f356b91dfcf5d1d24fa8c5dda67` (`v5.4.0` + 4 commits). Aguardando respostas a Q1–Q4 antes de executar via `/mustel-apply`.
- `[2026-12-25 17:48]` `Q1` (`D9`: migração integral para `musteltail`), `Q2` (`D10`: `serde` + `serde_json` + `regex`) e `Q3` (`D11`: binários pré-compilados em releases + `T28`) resolvidas pelo usuário. Apenas `Q4` (webhook do Band) segue em aberto.
