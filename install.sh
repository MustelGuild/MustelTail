#!/usr/bin/env bash
set -euo pipefail

REPO_URL="https://github.com/MustelGuild/MustelTail"
INSTALL_DIR="${MUSTELTAIL_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${MUSTELTAIL_VERSION:-}"
MODE="auto"
WORK_DIR=""
STAGED=""

usage() {
  cat <<'EOF'
Uso: install.sh [opções]

Instala apenas o binário `musteltail` em ~/.local/bin (ou em --dir).
Quando executado dentro do repositório local, compila via Cargo com --locked;
fora dele (ou com --from-release / --version), baixa da GitHub Release e valida
o SHA-256 usando SHA256SUMS.

Opções:
  --dir <caminho>     Diretório de destino (padrão: ~/.local/bin ou MUSTELTAIL_INSTALL_DIR)
  --version <vX.Y.Z>  Versão específica da release (padrão: latest ou MUSTELTAIL_VERSION)
  --from-source       Força build local com `cargo build --locked --release`
  --from-release      Força download da GitHub Release com verificação SHA256SUMS
  -h, --help          Mostra esta ajuda
EOF
}

die() {
  printf 'Erro: %s\n' "$1" >&2
  exit 1
}

cleanup() {
  if [ -n "$WORK_DIR" ] && [ -d "$WORK_DIR" ]; then
    rm -rf "$WORK_DIR"
  fi
  if [ -n "$STAGED" ] && [ -f "$STAGED" ]; then
    rm -f "$STAGED"
  fi
}
trap cleanup EXIT

while [ $# -gt 0 ]; do
  case "$1" in
    --dir)
      [ $# -ge 2 ] || die "a opção '--dir' exige um caminho"
      INSTALL_DIR="$2"
      shift 2
      ;;
    --version)
      [ $# -ge 2 ] || die "a opção '--version' exige uma versão X.Y.Z ou vX.Y.Z"
      VERSION="$2"
      shift 2
      ;;
    --from-source)
      [ "$MODE" != "release" ] || die "não combine '--from-source' com '--from-release'"
      MODE="source"
      shift
      ;;
    --from-release)
      [ "$MODE" != "source" ] || die "não combine '--from-source' com '--from-release'"
      MODE="release"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "opção desconhecida: '$1' (use --help)"
      ;;
  esac
done

[ -n "$INSTALL_DIR" ] || die "diretório de destino vazio"

if [ -n "$VERSION" ]; then
  if ! printf '%s\n' "$VERSION" | grep -qE '^v?[0-9]+\.[0-9]+\.[0-9]+$'; then
    die "versão inválida '$VERSION' (use X.Y.Z ou vX.Y.Z)"
  fi
  case "$VERSION" in
    v*) ;;
    *) VERSION="v$VERSION" ;;
  esac
  if [ "$MODE" = "source" ]; then
    die "não combine '--from-source' com '--version'"
  fi
  MODE="release"
fi

is_musteltail_repo() {
  local dir="$1"
  [ -f "$dir/Cargo.toml" ] && grep -qE '^name = "musteltail"$' "$dir/Cargo.toml"
}

detect_repo_root() {
  local script_src="${BASH_SOURCE[0]:-}"
  if [ -n "$script_src" ]; then
    local script_dir
    script_dir="$(cd "$(dirname "$script_src")" && pwd)"
    if is_musteltail_repo "$script_dir"; then
      printf '%s\n' "$script_dir"
      return 0
    fi
  fi
  if is_musteltail_repo "$PWD"; then
    printf '%s\n' "$PWD"
    return 0
  fi
  return 1
}

detect_asset() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os:$arch" in
    Linux:x86_64|Linux:amd64) printf 'musteltail-linux-x86_64\n' ;;
    Linux:aarch64|Linux:arm64) printf 'musteltail-linux-aarch64\n' ;;
    Darwin:x86_64) printf 'musteltail-macos-x86_64\n' ;;
    Darwin:arm64|Darwin:aarch64) printf 'musteltail-macos-aarch64\n' ;;
    *)
      die "plataforma não suportada pelo install.sh ($os/$arch); use 'cargo install --path .' ou o .exe das GitHub Releases no Windows"
      ;;
  esac
}

sha256_file() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{ print $1 }'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{ print $1 }'
  else
    die "nem 'sha256sum' nem 'shasum' encontrado; recusando instalar sem validar SHA-256"
  fi
}

install_binary() {
  local src="$1"
  [ -f "$src" ] || die "binário não encontrado: $src"
  mkdir -p "$INSTALL_DIR"
  STAGED="$(mktemp "$INSTALL_DIR/.musteltail.XXXXXX")"
  cp "$src" "$STAGED"
  chmod 0755 "$STAGED"
  mv -f "$STAGED" "$INSTALL_DIR/musteltail"
  STAGED=""
  "$INSTALL_DIR/musteltail" --help >/dev/null
}

REPO_ROOT=""
if [ "$MODE" != "release" ]; then
  if REPO_ROOT="$(detect_repo_root)"; then
    MODE="source"
  elif [ "$MODE" = "source" ]; then
    die "repositório MustelTail local não encontrado para '--from-source'"
  else
    MODE="release"
  fi
fi

if [ "$MODE" = "source" ]; then
  command -v cargo >/dev/null 2>&1 || die "'cargo' não encontrado; instale Rust ou use '--from-release'"
  printf 'Compilando musteltail localmente em %s...\n' "$REPO_ROOT"
  (cd "$REPO_ROOT" && cargo build --locked --release)
  install_binary "$REPO_ROOT/target/release/musteltail"
else
  command -v curl >/dev/null 2>&1 || die "'curl' não encontrado; instale curl ou use '--from-source'"
  ASSET="$(detect_asset)"
  if [ -n "$VERSION" ]; then
    BASE_URL="$REPO_URL/releases/download/$VERSION"
  else
    BASE_URL="$REPO_URL/releases/latest/download"
  fi
  WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/musteltail-install.XXXXXX")"
  printf 'Baixando %s e SHA256SUMS de %s...\n' "$ASSET" "$BASE_URL"
  curl --proto '=https' --tlsv1.2 -fsSL "$BASE_URL/$ASSET" -o "$WORK_DIR/$ASSET"
  curl --proto '=https' --tlsv1.2 -fsSL "$BASE_URL/SHA256SUMS" -o "$WORK_DIR/SHA256SUMS"

  EXPECTED="$(awk -v asset="$ASSET" '$2 == asset || $2 == ("*" asset) { print $1; exit }' "$WORK_DIR/SHA256SUMS")"
  if ! printf '%s\n' "$EXPECTED" | grep -qE '^[0-9a-fA-F]{64}$'; then
    die "checksum SHA-256 ausente ou inválido para '$ASSET' em SHA256SUMS"
  fi
  ACTUAL="$(sha256_file "$WORK_DIR/$ASSET")"
  EXPECTED_LC="$(printf '%s' "$EXPECTED" | tr '[:upper:]' '[:lower:]')"
  ACTUAL_LC="$(printf '%s' "$ACTUAL" | tr '[:upper:]' '[:lower:]')"
  if [ "$EXPECTED_LC" != "$ACTUAL_LC" ]; then
    die "falha na verificação SHA-256 para '$ASSET' (esperado: $EXPECTED_LC, obtido: $ACTUAL_LC)"
  fi
  install_binary "$WORK_DIR/$ASSET"
fi

printf 'Instalado: %s/musteltail\n' "$INSTALL_DIR"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *)
    printf 'Aviso: %s não está no seu PATH. Adicione:\n  export PATH="%s:$PATH"\n' "$INSTALL_DIR" "$INSTALL_DIR"
    ;;
esac
