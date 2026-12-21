#!/usr/bin/env bash
# Скрипт установки ai-cluster. После сборки образа доступен как digest-check.
set -euo pipefail

check() {
    cd "$(git rev-parse --show-toplevel)"
    unset DATABASE_URL TEST_REDIS_URL REDIS_URL TEST_DB_TEMPLATE
    export CI=true CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
    export RUST_TEST_THREADS=1 GOMAXPROCS=2 GOMEMLIMIT=768MiB GOTOOLCHAIN=local
    export NODE_OPTIONS=--max-old-space-size=1408
    local mode=${1:-} scope=${2:-}
    case "$mode" in
        rust)
            [[ $# == 2 && $scope =~ ^anime-[a-z-]+$ ]] || return 2
            cd api
            cargo fmt -p "$scope" -- --check
            cargo test --locked -q -p "$scope" --lib --bins
            ;;
        contract)
            cd api
            cargo test --locked -q -p anime-api --test contract
            ;;
        go)
            [[ $# == 2 && ( $scope =~ ^bots/[a-z_]+$ || $scope == libs/go ) && -f $scope/go.mod ]] || return 2
            cd "$scope"
            go test -p 1 -count=1 ./...
            ;;
        web)
            [[ $# == 2 && $scope =~ ^(apps/(admin|site)|packages/(api|domain|i18n|shell|ui))$ ]] || return 2
            cd web
            pnpm install --frozen-lockfile --ignore-scripts --prefer-offline --reporter=append-only
            pnpm -C "$scope" run typecheck
            pnpm -C "$scope" run test --maxWorkers=1
            ;;
        docs)
            git show --check --format=oneline HEAD
            git diff --check HEAD
            ;;
        *)
            echo 'digest-check rust anime-llm | contract | go bots/announcer | web apps/site | docs' >&2
            return 2
            ;;
    esac
    echo "OK $mode $scope"
}

# Локальная проверка без установки. В образе команда без аргументов покажет справку.
if [[ ${0##*/} == digest-check || $# -gt 0 ]]; then
    check "$@"
    exit 0
fi

# Воркер запускает файл через bash от root до клонирования репозитория.
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends pkg-config libssl-dev cmake
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export RUSTUP_HOME="$tmp/rustup" CARGO_HOME="$tmp/cargo"
curl -fsSL --proto '=https' --tlsv1.2 --retry 3 https://sh.rustup.rs -o "$tmp/rustup.sh"
sh "$tmp/rustup.sh" -y --no-modify-path --profile minimal --default-toolchain 1.97.0 -c clippy,rustfmt
tc=("$RUSTUP_HOME"/toolchains/1.97.0-*)
cp -a "${tc[0]}/bin/." /usr/local/bin/
cp -a "${tc[0]}/lib/." /usr/local/lib/
unset CARGO_HOME RUSTUP_HOME

arch=$(dpkg --print-architecture)
case "$arch" in
    amd64) sum=625e6b3f7170876645a980a9c5813c1bba8b3182ba2d06f002b8dcbb599b9f1f ;;
    arm64) sum=f9d17b1a3568a74cf5ff519f43de64dd6b90460fb0fc875324b3df8aba991428 ;;
    *) echo "Go: неизвестная архитектура $arch" >&2; exit 1 ;;
esac
curl -fsSL --proto '=https' --retry 3 "https://go.dev/dl/go1.26.12.linux-$arch.tar.gz" -o "$tmp/go.tgz"
echo "$sum  $tmp/go.tgz" | sha256sum -c -
tar -C /usr/local -xzf "$tmp/go.tgz"
# Каталоги модулей должны удаляться от UID агента при очистке временного HOME.
echo GOFLAGS=-modcacherw >>/usr/local/go/go.env
ln -sf /usr/local/go/bin/{go,gofmt} /usr/local/bin/
npm install -g --ignore-scripts --no-audit --no-fund pnpm@10.28.0
install -m 755 "$0" /usr/local/bin/digest-check
rustc -V
cargo -V
cargo fmt --version
cargo clippy -V
go version
node -v
pnpm -v
