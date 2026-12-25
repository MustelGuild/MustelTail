# Instalação — MustelTail

O **MustelTail** é um projeto de hobby baseado em [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) (MIT), com os hooks e utilitários reescritos em um único binário Rust (`musteltail`).

## 1. Instalar o binário `musteltail`

### Opção recomendada — Script instalador (Linux/macOS)

```bash
# Dentro do clone: compila localmente com --locked e instala em ~/.local/bin
# Fora do clone: baixa a release mais recente e valida SHA256SUMS
./install.sh

# Forçar download da GitHub Release (opcionalmente fixando versão e pasta)
./install.sh --from-release
./install.sh --version v0.1.0 --dir ~/.local/bin
```

O script instala apenas o binário; a configuração por agente segue na seção 2.

### Opção A — Binário pré-compilado (GitHub Releases)

Baixe o arquivo da sua plataforma em **Releases** (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64` ou `windows-x86_64`) junto com `SHA256SUMS` e verifique a integridade antes de instalar:

```bash
sha256sum -c SHA256SUMS --ignore-missing
```

Coloque o binário `musteltail` (ou `musteltail.exe`) em um diretório que esteja no `PATH` não-interativo usado pelo seu agente/IDE (por exemplo `~/.local/bin` ou `~/.cargo/bin`).

### Opção B — Compilar localmente a partir do código-fonte

```bash
cargo install --path .
```

## 2. Configurar por ecossistema

### Claude Code

```text
/plugin marketplace add MustelGuild/MustelTail
/plugin install musteltail@musteltail
```

Opcional (statusline): adicione ao `~/.claude/settings.json`:

```json
{
  "statusLine": { "type": "command", "command": "musteltail statusline" }
}
```

### Codex

```bash
codex plugin marketplace add MustelGuild/MustelTail
codex plugin add musteltail@musteltail
```

Abra `/hooks` no Codex para revisar e confiar nos hooks (`musteltail activate`, `musteltail subagent`, `musteltail mode-tracker`).

### OpenCode

Adicione ao `opencode.json` do projeto (ou use o caminho absoluto para compartilhar entre projetos):

```json
{ "plugins": ["./.opencode/plugins"] }
```

O adaptador fino em `.opencode/plugins/` delega instruções e configuração padrão ao binário `musteltail` (com fallback seguro para `AGENTS.md`).

### `.agents`

Copie [`.agents/rules/musteltail.md`](.agents/rules/musteltail.md) para o seu projeto ou use `.agents/plugins/marketplace.json`. As skills ficam em `skills/musteltail*/`.

### GitHub Copilot / Copilot CLI

- **Copilot CLI (plugin):** `copilot plugin marketplace add MustelGuild/MustelTail` e `copilot plugin install musteltail@musteltail`.
- **Copilot (instruction-only):** copie [`.github/copilot-instructions.md`](.github/copilot-instructions.md) para o repositório.

### Antigravity / Gemini CLI

- **Gemini CLI:** `gemini extensions install https://github.com/MustelGuild/MustelTail` (carrega `AGENTS.md`, `commands/` e `skills/`; não há `hooks/hooks.json` na raiz para evitar conflito com nomes de eventos).
- **Antigravity:** `agy plugin install https://github.com/MustelGuild/MustelTail` ou copie `AGENTS.md` / `.agents/rules/musteltail.md` para o workspace.

### Hermes Agent

```bash
git clone https://github.com/MustelGuild/MustelTail.git ~/.hermes/plugins/musteltail
hermes plugins enable musteltail
```

O adaptador fino `__init__.py` usa apenas stdlib do Python e chama `musteltail` sem `shell=True` (com fallback seguro para `AGENTS.md`).

## 3. Configuração padrão

Ordem de precedência:
1. Variável `MUSTELTAIL_DEFAULT_MODE` (`off` | `lite` | `full` | `ultra`)
2. Arquivo `~/.config/musteltail/config.json` (Windows: `%APPDATA%\musteltail\config.json`): `{"defaultMode": "lite"}`
3. Padrão: `full`

Variáveis opcionais:
- `MUSTELTAIL_MAP=0` desativa o mapa de codebase no `SessionStart`.
- `MUSTELTAIL_MAP_CHARS=<n>` ajusta o limite de caracteres do mapa (padrão `2000`).
- `MUSTELTAIL_SUBAGENT_MATCHER=<regex>` restringe injeção em subagentes por `agent_type` (regex linear, case-insensitive).

## 4. Desinstalação

Execute antes de remover o plugin no host:

```bash
musteltail uninstall
```

Remove flags de modo, `config.json` e apenas o segmento próprio de `statusLine` em `~/.claude/settings.json`.
