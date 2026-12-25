# MustelTail

Versão própria e independente em **Rust** do [Ponytail](https://github.com/DietrichGebert/ponytail), reunindo hooks, mapa de codebase, statusline, utilitários e auditoria manual do upstream em um único binário CLI (`musteltail`).

> **Projeto de hobby:** este repositório é mantido por **[@liphvf](https://github.com/liphvf)** para atender às suas próprias necessidades de fluxo de trabalho (reescrita em Rust com poucas dependências, controle manual de *supply chain* e customizações pessoais). Não há compromisso de paridade contínua com o projeto original nem de suporte formal.

## Créditos ao projeto original

Este projeto é baseado no **[Ponytail](https://github.com/DietrichGebert/ponytail)**, criado por **Dietrich Gebert** e distribuído sob a licença MIT. A ideia, os prompts, a arquitetura de adaptadores multiagente e as regras originais pertencem ao projeto original — se você procura a versão oficial e mantida pelo autor, utilize diretamente [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail).

O texto integral da licença MIT e o aviso de copyright original são preservados em [`LICENSE`](LICENSE), ao lado do aviso deste repositório.

## Ecossistemas suportados

- **Claude Code** (plugin + hooks nativos + `musteltail statusline`)
- **Codex** (plugin + hooks nativos)
- **OpenCode** (adaptador fino JS delegando ao CLI `musteltail`)
- **`.agents`** (marketplace + `.agents/rules/musteltail.md` + `skills/`)
- **GitHub Copilot / Copilot CLI** (plugin + hooks + `.github/copilot-instructions.md`)
- **Antigravity / Gemini CLI** (`plugin.json`, `gemini-extension.json`, `commands/`, `skills/`, `AGENTS.md`)
- **Hermes Agent** (`plugin.yaml` + adaptador fino Python stdlib delegando ao CLI `musteltail`)

Consulte [`INSTALL.md`](INSTALL.md) e [`docs/agent-portability.md`](docs/agent-portability.md) para detalhes de instalação por agente.

## Subcomandos do CLI `musteltail`

| Subcomando | O que faz |
|---|---|
| `upstream-review` | Faz fetch somente leitura do upstream (espelho *bare* SHA-1 automático em `.upstream/ponytail.git`) e lista commits novos com análise de risco |
| `activate` | Hook `SessionStart`: grava modo ativo, filtra `SKILL.md`, anexa mapa do repositório e sugere `statusline` no Claude Code |
| `mode-tracker` | Hook `UserPromptSubmit`: interpreta `/musteltail [lite\|full\|ultra\|off\|default <modo>]` e frases de desativação |
| `subagent` | Hook `SubagentStart`: propaga regras para subagentes com filtro opcional `MUSTELTAIL_SUBAGENT_MATCHER` (regex linear) |
| `map` | Gera mapa compacto de exports/símbolos do projeto (`MUSTELTAIL_MAP_CHARS`, padrão `2000`) |
| `statusline` | Imprime badge ANSI cross-platform (`[MUSTELTAIL]` / `[MUSTELTAIL:ULTRA]`) |
| `check-rule-copies` | Valida `.agents/rules/musteltail.md` e `.github/copilot-instructions.md` contra `AGENTS.md` e invariantes |
| `check-versions` | Valida consistência de semver entre `Cargo.toml`, `plugin.yaml`, manifests JSON e tag de release |
| `uninstall` | Remove flags de modo, `config.json` e apenas o segmento próprio de `statusLine` em `settings.json` |

## Dependências Rust

Apenas 2 crates diretas (aprovadas e justificadas):
- `serde_json`: leitura/escrita segura de JSON sem perda de campos (`config.json`, `settings.json`, payloads stdin/stdout dos hooks).
- `regex`: matching linear O(n) imune a ReDoS (`subagent`, `map` e `uninstall`).

`upstream-review` e `sha256` (FIPS 180-4) usam apenas `std`.

## Instalação e uso

### Script instalador (Linux/macOS)

```bash
./install.sh                  # build local no repo ou release + SHA256SUMS fora dele
./install.sh --from-release   # força download da release em ~/.local/bin
```

### Binários pré-compilados (GitHub Releases)

Baixe o binário da sua plataforma (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64` ou `windows-x86_64`) e `SHA256SUMS` na página de Releases, e valide antes de usar:

```bash
sha256sum -c SHA256SUMS --ignore-missing
```

### Build local com Rust

```bash
cargo install --path .
```

### Rotina de revisão do upstream

```bash
# Buscar novidades e auditar commits novos (sem merge/rebase automático)
musteltail upstream-review

# Revisar localmente sem rede a partir de um hash específico
musteltail upstream-review --no-fetch --from <hash>

# Verificações locais
cargo test
cargo run -- check-rule-copies
cargo run -- check-versions
```

## Política de upstream e segurança

- O remoto `upstream` (`https://github.com/DietrichGebert/ponytail`) tem push bloqueado (`no_push`) e não importa tags (`--no-tags`).
- Nunca há merge ou rebase automático: cada mudança é lida manualmente antes de decidir se será portada ou ignorada em [`UPSTREAM.md`](UPSTREAM.md).
- Nenhum script ou dependência vinda diretamente do upstream é instalado ou executado sem revisão prévia.
- Módulo **Band & Board** (e webhook) e os demais hosts não listados acima ficam fora do escopo inicial.

## Licença

[MIT](LICENSE) — `Copyright (c) 2026 DietrichGebert` e `Copyright (c) 2026 Filiphe Vilar Figueiredo`.
