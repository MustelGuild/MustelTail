# Upstream Tracking

- **Repository:** https://github.com/DietrichGebert/ponytail
- **Remote:** `upstream`
- **Branch:** `main`
- **Last reviewed commit:** `c01848810e995f356b91dfcf5d1d24fa8c5dda67`
- **Last reviewed date:** 2026-12-25
- **Upstream commit date:** 2026-12-14
- **Upstream base version:** v5.4.0 (+4 commits)

## Política de revisão

- Nunca executar `git merge`, `git rebase`, `git pull` ou `git checkout` automático a partir do `upstream`.
- O push para `upstream` fica bloqueado (`no_push`) e as tags do upstream não são importadas (`--no-tags`).
- Como o `MustelTail` usa objetos SHA-256 e o repositório `ponytail` usa SHA-1, `musteltail upstream-review` mantém automaticamente um espelho *bare* SHA-1 isolado em `.upstream/ponytail.git` (ignorado pelo Git, sem working tree e com hooks desabilitados) usando a URL do remoto `upstream` — tornando impossível um merge acidental no `MustelTail`.
- Sempre rodar `cargo run -- upstream-review` antes de portar qualquer mudança, revisando manualmente os commits e os alertas de segurança (dependências, código remoto, CI/workflows, binários, ofuscação e permissões).
- Nunca instalar nem executar código vindo diretamente do upstream sem revisão prévia.

## Histórico de revisões

- `c01848810e995f356b91dfcf5d1d24fa8c5dda67` (2026-12-25): exploração inicial completa do repositório original em pasta isolada (`/tmp/ponytail-upstream-inspect`, hooks do Git desabilitados) e porte em Rust concluído para os 7 ecossistemas iniciais no CLI único `musteltail`.

## Portado

- `LICENSE`: texto MIT original preservado com `Copyright (c) 2026 DietrichGebert` ao lado de `Copyright (c) 2026 Filiphe Vilar Figueiredo`.
- Base declarativa (namespace migrado para `musteltail`): `AGENTS.md`, `skills/plugin.json`, 7 skills em `skills/musteltail*/SKILL.md`, 2 cópias sincronizadas de regras (`.agents/rules/musteltail.md` e `.github/copilot-instructions.md`), 7 comandos em `commands/musteltail*.toml` e 7 comandos em `.opencode/command/musteltail*.md`.
- Núcleo compartilhado em Rust (`src/core/`): `sha256.rs` (FIPS 180-4 em `std`), `config.rs` (precedência `MUSTELTAIL_*` / XDG / `%APPDATA%`, flags seguras e escrita atômica), `instructions.rs` (filtro por nível + fallback) e `runtime.rs` (detecção e formato JSON para Claude Code, Codex e GitHub Copilot, leitura UTF-8 com timeout fail-open).
- Subcomandos Rust de hooks/mapa/statusline (`src/hooks/`): `activate`, `mode-tracker`, `subagent` (regex linear O(n)), `map` e `statusline` (badge ANSI cross-platform).
- Subcomandos Rust utilitários (`src/tools/`): `check-rule-copies`, `check-versions` e `uninstall`.
- Subcomando Rust de auditoria do upstream (`src/upstream_review/`): `upstream-review` (0 crates externas no módulo, espelho *bare* SHA-1 automático).
- Manifests dos 7 ecossistemas alvo: `hooks/{claude-codex-hooks,copilot-hooks}.json` (sem `hooks/hooks.json` na raiz), `.claude-plugin/{plugin,marketplace}.json`, `.codex-plugin/plugin.json`, `.github/plugin/{plugin,marketplace}.json`, `.agents/plugins/marketplace.json`, `gemini-extension.json`, `plugin.json`, `plugin.yaml`, `opencode.json` e `package.json`.
- Adaptadores finos *in-process* delegando lógica ao CLI `musteltail`: `.opencode/plugins/` (OpenCode, JS sem `shell: true`) e `__init__.py` (Hermes Agent, Python stdlib sem `shell=True`).
- Documentação: `README.md`, `INSTALL.md` e `docs/agent-portability.md`.
- Testes e CI/CD: `tests/cli_hooks.rs`, `tests/repo_integrity.rs`, `.github/workflows/ci.yml` e `.github/workflows/release.yml` (Actions pinadas por SHA de 40 caracteres e `SHA256SUMS`).

## Ignorado / Não portado

- Hosts adiados fora do escopo inicial: Cursor, OpenClaw/ClawHub, Pi / Oh My Pi (`pi-extension/`), Qoder, CodeBuddy, Devin CLI, Grok Build, Kimi Code, Windsurf, Cline e Kiro (podem ser portados em planos futuros se necessário).
- Módulo Band & Board do Claude Code (`hooks/band/*`, `hooks/claude-band.json`, `hooks/ponytail-band-import.js`, `ledger`, `threads` e webhook de métricas): exclusivo do Claude Code 2.1.290+, ~60% do código e parte mais volátil do upstream, sem impacto na qualidade do código gerado.
- `.github/workflows/publish.yml`: workflow de publicação voltado ao pacote npm `@dietrichgebert/ponytail`.
- Banners, patrocinadores e badges promocionais específicos do repositório original.
- Execução direta de scripts Node/Python do upstream sem revisão e reescrita prévia.
