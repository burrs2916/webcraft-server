#!/usr/bin/env bash
# 交叉编译 webcraft-server 二进制产物
# 依赖：rustup target add <target>；cargo install cargo-zigbuild --locked
# 用法：./build.sh [target ...]（默认 x86_64-unknown-linux-musl）
# 产物输出到 dist/ 目录，命名为 webcraft-server-<arch>
set -euo pipefail

cd "$(dirname "$0")"

targets=("$@")
if [ ${#targets[@]} -eq 0 ]; then
  targets=("x86_64-unknown-linux-musl")
fi

mkdir -p dist

for target in "${targets[@]}"; do
  echo "==> building $target"
  cargo zigbuild --release --target "$target" -p webcraft-server

  # 提取架构名（如 x86_64-unknown-linux-musl → x86_64）
  arch=$(echo "$target" | cut -d- -f1)
  src="target/$target/release/webcraft-server"
  dst="dist/webcraft-server-linux-$arch"

  cp "$src" "$dst"
  echo "==> $dst ($(du -h "$dst" | cut -f1))"
done

echo ""
echo "✅ 构建完成，产物在 dist/ 目录"
echo "将 dist/ 下的二进制复制到 web-craft 项目的 bin/ 目录即可用于部署："
echo "  cp dist/webcraft-server-linux-x86_64 ../web-craft/bin/"
