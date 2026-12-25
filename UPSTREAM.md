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

## Planejado (porte completo em CLI único `musteltail`)

- Prompts, regras e skills: `skills/*/SKILL.md`, `AGENTS.md`, cópias sincronizadas de regras (`.cursor/rules/`, `.windsurf/rules/`, `.clinerules/`, `.qoder/rules/`, `.kiro/steering/`, `.github/copilot-instructions.md`, `.agents/rules/`), `commands/*.toml` e `.opencode/command/*.md`.
- Subcomandos do CLI Rust substituindo hooks: `activate`, `mode-tracker`, `subagent`, `map`, `statusline` e núcleo compartilhado de configuração, instruções e runtime por host.
- Subcomandos do CLI Rust substituindo scripts utilitários: `cursor-hooks`, `uninstall`, `check-rule-copies`, `check-versions`, `build-openclaw-skills` e `publish-openclaw-skills`.
- Manifests de todos os agentes/hosts e adaptadores finos *in-process* (`.opencode/plugins/`, `pi-extension/`, `__init__.py`), delegando ao CLI Rust onde aplicável.
- Testes automatizados cobrindo o CLI e os fluxos portados.

## Ignorado / Não portado

- Módulo Band & Board do Claude Code (`hooks/band/*`, `hooks/claude-band.json`, `hooks/ponytail-band-import.js`, `ledger`, `threads` e webhook de métricas): exclusivo do Claude Code 2.1.290+, ~60% do código e parte mais volátil do upstream, sem impacto na qualidade do código gerado.
- `.github/workflows/publish.yml`: workflow de publicação voltado ao pacote npm `@dietrichgebert/ponytail`.
- Banners, patrocinadores e badges promocionais específicos do repositório original.
- Execução direta de scripts Node/Python do upstream sem revisão e reescrita prévia.
