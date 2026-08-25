# ==================== 构建阶段 ====================
FROM rust:1.80-bookworm AS builder

WORKDIR /app

# 先复制依赖文件，利用 Docker 缓存
COPY Cargo.toml Cargo.lock ./

# 创建一个空的 src 目录来预构建依赖
RUN mkdir -p src && echo "fn main() {}" > src/main.rs
RUN cargo build --release 2>/dev/null || true

# 复制源代码
COPY src ./src
COPY server.toml.example ./

# 正式构建
RUN cargo build --release

# ==================== 运行阶段 ====================
FROM debian:bookworm-slim

# 安装运行时依赖
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# 从构建阶段复制二进制文件
COPY --from=builder /app/target/release/webcraft-server /app/webcraft-server
COPY --from=builder /app/server.toml.example /app/server.toml

# 创建必要目录
RUN mkdir -p /app/data/uploads /app/data/dist

# 暴露端口
EXPOSE 18080

# 健康检查
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:18080/healthz || exit 1

# 启动命令
ENTRYPOINT ["/app/webcraft-server"]
CMD ["--config", "/app/server.toml", "--work-dir", "/app/data"]
