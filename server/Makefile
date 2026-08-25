# webcraft-server Makefile
# 常用开发和部署命令

.PHONY: all build run test clean docker-build docker-up docker-down docker-logs

# 默认目标
all: build

# 开发构建
build:
	cargo build

# 生产构建
release:
	cargo build --release

# 开发运行
run:
	cargo run

# 运行测试
test:
	cargo test

# 代码检查
check:
	cargo check

# 代码格式检查
fmt-check:
	cargo fmt -- --check

# 格式化代码
fmt:
	cargo fmt

# Clippy 检查
lint:
	cargo clippy -- -D warnings

# 清理构建产物
clean:
	cargo clean

# ============= Docker =============

# 构建 Docker 镜像
docker-build:
	docker build -t webcraft-server:latest .

# 启动所有服务（Docker Compose）
docker-up:
	docker compose up -d

# 停止所有服务
docker-down:
	docker compose down

# 重启服务
docker-restart:
	docker compose restart server

# 查看服务日志
docker-logs:
	docker compose logs -f server

# 重新构建并启动
docker-rebuild:
	docker compose up -d --build server

# 查看服务状态
docker-ps:
	docker compose ps

# 进入服务容器
docker-shell:
	docker compose exec server /bin/bash

# ============= 数据库 =============

# 数据库备份
db-backup:
	@echo "备份数据库到 backup_$$(date +%Y%m%d_%H%M%S).sql"
	@docker compose exec -T postgres pg_dump -U webcraft webcraft > backup_$$(date +%Y%m%d_%H%M%S).sql

# 数据库迁移（开发环境）
db-migrate:
	cargo run -- --config server.toml.example

# ============= 健康检查 =============

# 健康检查
health:
	curl -s http://localhost:18080/healthz | jq .

# 测试登录
test-login:
	@curl -s -X POST http://localhost:18080/api/auth/login \
		-H "Content-Type: application/json" \
		-d '{"username":"admin","password":"admin123"}' | jq .
