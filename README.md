# webcraft-server

可配置的后端引擎，支持动态路由、数据模型、RBAC 权限、插件系统。

[![CI](https://github.com/burrs2916/webcraft-server/actions/workflows/ci.yml/badge.svg)](https://github.com/burrs2916/webcraft-server/actions/workflows/ci.yml)
[![Build & Release](https://github.com/burrs2916/webcraft-server/actions/workflows/build.yml/badge.svg)](https://github.com/burrs2916/webcraft-server/actions/workflows/build.yml)

## 项目结构

```
webcraft-server/
├── server/          # 主服务（axum + PostgreSQL + Redis）
├── common/          # 共享 crate（配置、模型、工具）
├── Cargo.toml       # workspace 根
├── Makefile         # 常用命令
├── Dockerfile       # Docker 构建
├── docker-compose.yml
├── build.sh         # 交叉编译脚本
└── deploy/          # 部署脚本
    ├── init-server.sh
    ├── deploy-server.sh
    └── ...
```

## 快速开始

### 本地开发

```bash
# 依赖：PostgreSQL + Redis
cp server/server.toml.example server/server.toml
# 修改 server.toml 中的数据库和 Redis 配置

# 运行
cargo run -p webcraft-server
```

### 构建发布版本

```bash
# 当前平台
cargo build --release -p webcraft-server

# Linux musl 静态编译（用于部署）
./build.sh
```

### GitHub Actions 自动构建

每次 push 到 main 分支或打 tag 时，GitHub Actions 会自动编译多平台版本：

| 平台 | 架构 | 产物名 |
|------|------|--------|
| Linux | x86_64 | `webcraft-server-linux-x86_64` |
| Linux | aarch64 | `webcraft-server-linux-aarch64` |
| macOS | x86_64 | `webcraft-server-macos-x86_64` |
| macOS | aarch64 (Apple Silicon) | `webcraft-server-macos-aarch64` |
| Windows | x86_64 | `webcraft-server-windows-x86_64.exe` |

**打 tag 发布**：
```bash
git tag v0.1.0
git push origin v0.1.0
```
GitHub Actions 会自动创建 Release 并上传所有平台的二进制文件。

## 功能特性

- **动态路由**：从数据库加载路由配置，无需重启
- **数据模型引擎**：通过配置定义数据表，自动生成 CRUD API
- **RBAC 权限**：用户-角色-权限三级模型，细粒度权限控制
- **JWT 认证**：access token + refresh token 双令牌机制
- **插件系统**：支持动态加载和管理插件
- **文件上传**：内置文件上传和静态文件服务
- **审计日志**：完整的操作审计记录
- **缓存**：Redis 缓存支持

## 部署

二进制直接上传到服务器，通过 systemd 管理。详见 `deploy/` 目录。
