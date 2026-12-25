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

- `c01848810e995f356b91dfcf5d1d24fa8c5dda67` (2026-12-25): exploração inicial completa do repositório original em pasta isolada (`/tmp/ponytail-upstream-inspect`, hooks do Git desabilitados). Estrutura, scripts, hooks, plugins, regras, manifests, workflows de CI e dependências mapeados. Nenhuma dependência externa de runtime no `package.json`. Nada foi instalado ou executado.

## Portado

- `LICENSE`: texto MIT original preservado com `Copyright (c) 2026 DietrichGebert` ao lado de `Copyright (c) 2026 Filiphe Vilar Figueiredo`.

## Planejado (CLI único `musteltail` — 7 ecossistemas iniciais)

- Prompts, regras e skills: `skills/musteltail*/SKILL.md`, `AGENTS.md`, cópias sincronizadas de regras (`.agents/rules/musteltail.md` e `.github/copilot-instructions.md`), `commands/musteltail*.toml` e `.opencode/command/musteltail*.md`.
- Subcomandos do CLI Rust substituindo hooks: `activate`, `mode-tracker`, `subagent`, `map`, `statusline` e núcleo compartilhado de configuração, instruções e runtime para Claude Code, Codex e GitHub Copilot / VS Code Copilot.
- Subcomandos do CLI Rust substituindo scripts utilitários: `uninstall`, `check-rule-copies` e `check-versions`.
- Manifests dos 7 ecossistemas alvo (Claude Code, Codex, OpenCode, `.agents`, GitHub Copilot/CLI, Antigravity/Gemini e Hermes Agent, incluindo `plugin.yaml`) e adaptadores finos *in-process* do OpenCode (`.opencode/plugins/`) e do Hermes Agent (`__init__.py`, Python stdlib), delegando lógica ao CLI Rust onde aplicável.
- Testes automatizados cobrindo o CLI e os fluxos portados.

## Ignorado / Não portado

- Hosts adiados fora do escopo inicial: Cursor, OpenClaw/ClawHub, Pi / Oh My Pi (`pi-extension/`), Qoder, CodeBuddy, Devin CLI, Grok Build, Kimi Code, Windsurf, Cline e Kiro (podem ser portados em planos futuros se necessário).
- Módulo Band & Board do Claude Code (`hooks/band/*`, `hooks/claude-band.json`, `hooks/ponytail-band-import.js`, `ledger`, `threads` e webhook de métricas): exclusivo do Claude Code 2.1.290+, ~60% do código e parte mais volátil do upstream, sem impacto na qualidade do código gerado.
- `.github/workflows/publish.yml`: workflow de publicação voltado ao pacote npm `@dietrichgebert/ponytail`.
- Banners, patrocinadores e badges promocionais específicos do repositório original.
- Execução direta de scripts Node/Python do upstream sem revisão e reescrita prévia.
