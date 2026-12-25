# MustelTail

Versão própria e independente em **Rust** do [Ponytail](https://github.com/DietrichGebert/ponytail), reunindo hooks, scripts utilitários e auditoria manual do upstream em um único binário CLI (`musteltail`).

> **Projeto de hobby:** este repositório é mantido por **Filiphe Vilar Figueiredo** para atender às suas próprias necessidades de fluxo de trabalho (reescrita em Rust com poucas dependências, controle manual de *supply chain* e customizações pessoais). Não há compromisso de paridade contínua com o projeto original nem de suporte formal.

## Créditos ao projeto original

Este projeto é baseado no **[Ponytail](https://github.com/DietrichGebert/ponytail)**, criado por **Dietrich Gebert** e distribuído sob a licença MIT. A ideia, os prompts, a arquitetura de adaptadores multiagente e as regras originais pertencem ao projeto original — se você procura a versão oficial e mantida pelo autor, utilize diretamente [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail).

O texto integral da licença MIT e o aviso de copyright original são preservados em [`LICENSE`](LICENSE), ao lado do aviso deste repositório.

## Estado atual

### Implementado

- CLI único `musteltail` em Rust (edition 2024) com **zero dependências externas**.
- Subcomando `upstream-review`:
  - Faz *fetch* somente leitura do repositório original (sem `merge`, `rebase`, `pull` ou `checkout`).
  - Como o `MustelTail` usa objetos Git SHA-256 e o `ponytail` usa SHA-1, mantém automaticamente um espelho *bare* SHA-1 isolado em `.upstream/ponytail.git` (ignorado pelo Git, sem *working tree* e com hooks desabilitados).
  - Lista commits novos desde o hash registrado em [`UPSTREAM.md`](UPSTREAM.md) com autor, data, mensagem e arquivos alterados (incluindo mudanças de modo e arquivos binários).
  - Sinaliza pontos suspeitos (`ALTO`, `MEDIO`, `INFO`) em **Dependências**, **Código remoto**, **CI / Workflows**, **Binários**, **Ofuscação**, **Permissões** e **Histórico reescrito**.
- Rastreamento manual do commit base e do que foi portado ou ignorado em [`UPSTREAM.md`](UPSTREAM.md).

### Planejado

- Porte em Rust (no mesmo CLI `musteltail`) das regras/skills, hooks de ciclo de vida, statusline, scripts utilitários e adaptadores para os 7 ecossistemas alvo iniciais: **Claude Code**, **Codex**, **OpenCode**, **`.agents`**, **GitHub Copilot**, **Antigravity / Gemini** e **Hermes Agent**.

## Como usar agora

Pré-requisitos: **Rust** (`cargo`) e **Git**.

```bash
# Ver ajuda do CLI
cargo run -- --help

# Buscar novidades do upstream e gerar o relatório de revisão
cargo run -- upstream-review

# Revisar localmente a partir de um commit específico (sem fetch)
cargo run -- upstream-review --no-fetch --from <hash>

# Rodar os testes automatizados
cargo test
```

## Política de upstream e segurança

- O remoto `upstream` (`https://github.com/DietrichGebert/ponytail`) tem push bloqueado (`no_push`) e não importa tags (`--no-tags`).
- Nunca há merge ou rebase automático: cada mudança é lida manualmente antes de decidir se será portada ou ignorada.
- Nenhum script ou dependência vinda diretamente do upstream é instalado ou executado sem revisão prévia.
- Dependências em Rust são mantidas no mínimo possível e justificadas uma a uma.

## Licença

[MIT](LICENSE) — `Copyright (c) 2026 DietrichGebert` e `Copyright (c) 2026 Filiphe Vilar Figueiredo`.
