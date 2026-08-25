# 自动化部署使用指南

## 概述

webcraft-server 提供了一套**源码上传 → 服务器自动编译 → 自动运行**的智能化部署方案。

```
本地开发机                          云服务器
┌─────────────┐                    ┌─────────────────────┐
│  写代码      │  -- 打包上传 -->   │  接收源码包         │
│  deploy-push │                    │  ↓                  │
│  .sh         │  <-- 实时日志 --   │  自动编译（cargo）  │
│             │                    │  ↓                  │
│             │                    │  备份旧版本         │
│             │                    │  ↓                  │
│             │                    │  平滑重启服务       │
│             │                    │  ↓                  │
│             │                    │  健康检查验证       │
└─────────────┘                    └─────────────────────┘
```

## 文件清单

| 文件 | 用途 | 运行位置 |
|------|------|---------|
| `init-server.sh` | 服务器环境一键初始化 | 服务器 |
| `deploy-server.sh` | 服务器端部署（编译+重启） | 服务器 |
| `deploy-push.sh` | 本地推送部署 | 本地电脑 |
| `.deploy.env.example` | 部署配置模板 | 本地电脑 |
| `server.prod.toml` | 生产环境配置模板 | 服务器 |
| `webcraft.service` | systemd 服务文件 | 服务器 |

## 快速开始（3 步完成部署）

### 第 1 步：服务器初始化

```bash
# 1. SSH 登录服务器
ssh root@你的服务器IP

# 2. 上传 init-server.sh 到服务器
# （在本地终端执行）
scp deploy/init-server.sh root@你的服务器IP:/root/

# 3. 在服务器上执行初始化脚本
chmod +x init-server.sh
./init-server.sh

# 4. 初始化数据库（脚本执行完后手动执行）
su - postgres -c "createuser webcraft"
su - postgres -c "createdb webcraft -O webcraft"
su - postgres -c "alter user webcraft with password '你的数据库密码'"

# 5. 设置 Redis 密码
redis-cli CONFIG SET requirepass 你的Redis密码
echo "requirepass 你的Redis密码" >> /etc/redis/redis.conf
systemctl restart redis-server
```

### 第 2 步：本地配置

```bash
# 1. 进入 deploy 目录
cd deploy

# 2. 复制配置模板
cp .deploy.env.example .deploy.env

# 3. 修改配置
vim .deploy.env
```

修改以下内容：
```dotenv
DEPLOY_HOST=你的服务器IP
DEPLOY_USER=root
DEPLOY_PORT=22
DEPLOY_KEY=~/.ssh/id_rsa
```

> 确保本地已配置 SSH 密钥登录。如果还没有密钥，执行 `ssh-keygen` 生成，
> 然后执行 `ssh-copy-id root@你的服务器IP` 上传公钥。

### 第 3 步：一键部署

```bash
# 在项目根目录执行
./deploy/deploy-push.sh
```

脚本会自动完成：
1. ✅ 打包源码（排除 target、.git 等）
2. ✅ 上传到服务器
3. ✅ 解压并自动编译
4. ✅ 备份旧版本
5. ✅ 平滑重启服务
6. ✅ 健康检查验证

部署成功后会显示：
```
========== 部署成功 ==========
  服务器: 你的服务器IP
  源码包: webcraft-server-src-20240101_120000.tar.gz
```

## 部署流程详解

### 本地 → 服务器 推送流程

```
deploy-push.sh
    │
    ├─ 1. 打包源码（tar.gz，排除 target/.git 等）
    ├─ 2. scp 上传到服务器 /opt/webcraft/deploy/
    ├─ 3. SSH 触发远程部署脚本
    └─ 4. 实时显示服务器端部署日志
```

### 服务器端部署流程

```
deploy-server.sh
    │
    ├─ 1. 解压源码包到临时构建目录
    ├─ 2. cargo build --release（编译日志写入 build.log）
    │     └─ 失败 → 显示最后 50 行错误日志 → 退出
    ├─ 3. 备份当前二进制到 backups/ 目录（保留最近 5 个）
    ├─ 4. 复制新二进制到 /opt/webcraft/
    ├─ 5. 检查配置文件（首次部署自动复制示例配置）
    ├─ 6. 重启服务（systemd 或 直接运行）
    │     └─ 失败 → 自动回滚到上一个版本
    ├─ 7. 健康检查（最多 15 次重试，每次间隔 2 秒）
    └─ 8. 清理临时文件
```

## 常用操作

### 查看服务状态

```bash
# SSH 登录后执行
systemctl status webcraft

# 查看日志
journalctl -u webcraft -f

# 最近 100 行
journalctl -u webcraft -n 100
```

### 手动重启服务

```bash
systemctl restart webcraft
```

### 查看编译日志

```bash
tail -f /opt/webcraft/deploy/build.log
```

### 查看历史版本

```bash
ls -lh /opt/webcraft/backups/
```

### 手动回滚到上一个版本

```bash
# 查看备份
ls -t /opt/webcraft/backups/

# 回滚（替换为实际的备份文件名）
cp /opt/webcraft/backups/webcraft-server_xxxxxxxx.bak /opt/webcraft/webcraft-server
systemctl restart webcraft
```

### 重新部署（不更新代码）

```bash
# 直接在服务器上重新编译部署
/opt/webcraft/deploy/deploy-server.sh

# 或者用最新的源码包重新部署
/opt/webcraft/deploy/deploy-server.sh /opt/webcraft/deploy/最新的包.tar.gz
```

## 配置说明

### 部署配置（.deploy.env）

| 变量 | 说明 | 默认值 |
|------|------|--------|
| `DEPLOY_HOST` | 服务器地址（IP 或域名） | 必填 |
| `DEPLOY_USER` | SSH 用户名 | root |
| `DEPLOY_PORT` | SSH 端口 | 22 |
| `DEPLOY_KEY` | SSH 私钥路径 | ~/.ssh/id_rsa |
| `DEPLOY_REMOTE_DIR` | 远程部署目录 | /opt/webcraft/deploy |

### 服务器端配置（可在 deploy-server.sh 顶部修改）

| 变量 | 说明 | 默认值 |
|------|------|--------|
| `APP_NAME` | 应用名称 | webcraft-server |
| `APP_DIR` | 应用安装目录 | /opt/webcraft |
| `DEPLOY_DIR` | 部署工作目录 | /opt/webcraft/deploy |
| `BACKUP_DIR` | 备份目录 | /opt/webcraft/backups |
| `CONFIG_FILE` | 配置文件路径 | /etc/webcraft/server.toml |
| `MAX_BACKUPS` | 保留备份数量 | 5 |

## 首次部署注意事项

1. **首次编译较慢**：Rust 首次编译需要下载所有依赖，可能需要 5-15 分钟，取决于服务器配置和网络。后续部署因为有缓存，会快很多。

2. **配置文件**：首次部署会自动复制示例配置到 `/etc/webcraft/server.toml`，你需要修改数据库密码、Redis 密码和 JWT 密钥。

3. **默认管理员账号**：
   - 用户名：`admin`
   - 密码：`admin123`
   - ⚠️ **首次启动后请立即修改密码**

4. **端口**：服务默认监听 18080 端口，生产环境建议用 Nginx 反向代理到 80/443。

## 服务器配置建议

| 配置 | 最低配置 | 推荐配置 |
|------|---------|---------|
| CPU | 1 核 | 2 核+ |
| 内存 | 2 GB | 4 GB+ |
| 磁盘 | 20 GB SSD | 40 GB+ SSD |
| 带宽 | 1 Mbps | 5 Mbps+ |

> 编译阶段需要较大内存，如果服务器内存不足 2GB，建议增加 swap 分区：
> ```bash
> fallocate -l 2G /swapfile
> chmod 600 /swapfile
> mkswap /swapfile
> swapon /swapfile
> echo '/swapfile none swap sw 0 0' >> /etc/fstab
> ```

## 常见问题

### Q: 首次部署编译失败，提示内存不足

**A**: Rust 编译比较吃内存，建议：
1. 增加服务器内存到 2GB 以上
2. 添加 swap 分区（见上方说明）
3. 减少并行编译数：`CARGO_BUILD_JOBS=1 cargo build --release`

### Q: 部署成功但服务启动失败

**A**: 检查服务日志：
```bash
journalctl -u webcraft -n 100
```
常见原因：
- 数据库连接失败（检查配置文件中的数据库地址和密码）
- Redis 连接失败（检查 Redis 密码）
- 端口被占用（`netstat -tlnp | grep 18080`）

### Q: 如何修改服务端口

**A**: 编辑配置文件 `/etc/webcraft/server.toml`，修改 `port` 配置，然后重启服务。

### Q: 部署脚本提示找不到部署脚本

**A**: 首次部署会自动上传 `deploy-server.sh`。如果失败，手动上传：
```bash
scp deploy/deploy-server.sh root@服务器IP:/opt/webcraft/deploy/
ssh root@服务器IP "chmod +x /opt/webcraft/deploy/deploy-server.sh"
```

### Q: 如何加快编译速度

**A**: 几个优化建议：
1. 服务器选择 2 核以上配置
2. 使用国内 cargo 镜像源（初始化脚本已配置 rsproxy）
2. 开启 sccache 编译缓存
3. 升级到高 IO 云盘

### Q: 支持多环境部署吗（测试/生产）

**A**: 支持。你可以：
1. 为不同环境创建不同的 `.deploy.env` 文件（如 `.deploy.env.test`、`.deploy.env.prod`）
2. 修改 `deploy-push.sh` 支持指定配置文件
3. 或者直接修改 `DEPLOY_HOST` 部署到不同服务器
