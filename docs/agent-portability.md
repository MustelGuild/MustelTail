# Portabilidade entre agentes

O comportamento central do MustelTail vive em `AGENTS.md` e `skills/musteltail*/SKILL.md`. Os demais arquivos são manifests finos ou adaptadores mínimos que chamam o CLI único `musteltail`.

## Ecossistemas suportados

| Ecossistema | Arquivos | Hooks / Adaptador |
|---|---|---|
| **Claude Code** | `.claude-plugin/{plugin,marketplace}.json`, `hooks/claude-codex-hooks.json`, `skills/`, `AGENTS.md` | `musteltail activate`, `subagent`, `mode-tracker`, `statusline` |
| **Codex** | `.codex-plugin/plugin.json`, `hooks/claude-codex-hooks.json`, `skills/`, `AGENTS.md` | `musteltail activate`, `subagent`, `mode-tracker` |
| **OpenCode** | `opencode.json`, `.opencode/plugins/`, `.opencode/command/`, `skills/`, `AGENTS.md` | Adaptador fino JS delegando a `musteltail` (`shell: false`) |
| **`.agents`** | `.agents/plugins/marketplace.json`, `.agents/rules/musteltail.md`, `skills/` | Instruction-tier / marketplace |
| **GitHub Copilot / CLI** | `.github/plugin/{plugin,marketplace}.json`, `.github/copilot-instructions.md`, `hooks/copilot-hooks.json`, `commands/`, `skills/` | `musteltail activate`, `mode-tracker` |
| **Antigravity / Gemini CLI** | `plugin.json`, `gemini-extension.json`, `commands/`, `skills/`, `AGENTS.md` | Sem `hooks/hooks.json` na raiz para compatibilidade com Gemini CLI |
| **Hermes Agent** | `plugin.yaml`, `__init__.py`, `skills/`, `AGENTS.md` | Adaptador fino Python stdlib delegando a `musteltail` (`shell=False`) |

## Fora do escopo inicial

- Band & Board do Claude Code (excluído por volatilidade e por não afetar a qualidade do código gerado).
- Cursor, OpenClaw/ClawHub, Pi / Oh My Pi, Qoder, CodeBuddy, Devin CLI, Grok Build, Kimi Code, Windsurf, Cline e Kiro (podem ser adicionados em planos futuros).

## Créditos

Arquitetura e prompts originais baseados em [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) (MIT).
