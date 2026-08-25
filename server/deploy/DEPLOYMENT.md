# webcraft-server 部署运维手册

## 目录

1. [系统要求](#系统要求)
2. [部署方式一：Docker Compose（推荐）](#部署方式一docker-compose推荐)
3. [部署方式二：裸机 + systemd](#部署方式二裸机--systemd)
4. [Nginx 反向代理配置](#nginx-反向代理配置)
5. [配置说明](#配置说明)
6. [运维操作](#运维操作)
7. [常见问题](#常见问题)

---

## 系统要求

| 组件 | 最低要求 | 推荐配置 |
|------|---------|---------|
| CPU | 1 核 | 2 核+ |
| 内存 | 1 GB | 2 GB+ |
| 磁盘 | 10 GB | 20 GB+ SSD |
| 系统 | Linux x86_64 | Ubuntu 22.04 / Debian 12 / CentOS 8+ |
| Docker | 20.10+ | 24.0+ |

依赖组件：
- **PostgreSQL** 14+（推荐 16）
- **Redis** 6+（推荐 7）

---

## 部署方式一：Docker Compose（推荐）

### 1. 准备环境

```bash
# 安装 Docker（以 Ubuntu 为例）
curl -fsSL https://get.docker.com | bash
systemctl enable docker
systemctl start docker

# 验证
docker --version
docker compose version
```

### 2. 下载/上传代码

```bash
# 方式一：Git 克隆
git clone <your-repo-url> /opt/webcraft
cd /opt/webcraft/server

# 方式二：上传压缩包后解压
# tar -xzf webcraft-server.tar.gz -C /opt/webcraft
```

### 3. 配置环境变量

```bash
# 复制环境变量模板
cp .env.example .env

# 编辑配置，务必修改以下密码：
vim .env
```

需要修改的关键配置：
```dotenv
# 数据库密码（必须修改）
POSTGRES_PASSWORD=your_strong_password_here

# Redis 密码（必须修改）
REDIS_PASSWORD=your_strong_redis_password_here

# JWT 密钥（必须修改，建议 64 位随机字符串）
JWT_SECRET=your_very_long_and_random_jwt_secret_key
```

> 生成随机密钥：`openssl rand -hex 32`

### 4. 启动服务

```bash
# 构建并启动所有服务
docker compose up -d

# 查看启动日志
docker compose logs -f server

# 等待服务健康检查通过（约 15-30 秒）
docker compose ps
```

### 5. 验证部署

```bash
# 健康检查
curl http://localhost:18080/healthz

# 应该返回：{"status":"ok","version":"x.x.x"}

# 测试登录（默认管理员账号）
curl -X POST http://localhost:18080/api/auth/login \
  -H "Content-Type: application/json" \
  -d '{"username":"admin","password":"admin123"}'
```

> ⚠️ **重要**：首次启动后请立即修改默认管理员密码！

### 6. 常用 Docker Compose 命令

```bash
# 查看服务状态
docker compose ps

# 查看日志
docker compose logs -f server       # 跟踪服务端日志
docker compose logs -f postgres     # 数据库日志
docker compose logs -f redis        # Redis 日志

# 停止服务
docker compose stop

# 启动服务
docker compose start

# 重启服务
docker compose restart server

# 重新构建并启动（代码更新后）
docker compose up -d --build server

# 查看资源占用
docker compose top
docker stats
```

---

## 部署方式二：裸机 + systemd

### 1. 安装依赖

```bash
# 安装 PostgreSQL
apt update && apt install -y postgresql postgresql-contrib
systemctl enable postgresql
systemctl start postgresql

# 安装 Redis
apt install -y redis-server
systemctl enable redis-server
systemctl start redis-server
```

### 2. 配置 PostgreSQL

```bash
# 创建数据库和用户
su - postgres
psql
```

```sql
CREATE USER webcraft WITH PASSWORD 'your_strong_password';
CREATE DATABASE webcraft OWNER webcraft;
\q
```

```bash
exit
```

### 3. 配置 Redis 密码

```bash
# 设置 Redis 密码
redis-cli CONFIG SET requirepass your_strong_redis_password

# 持久化到配置文件
echo "requirepass your_strong_redis_password" >> /etc/redis/redis.conf
systemctl restart redis-server
```

### 4. 创建运行用户和目录

```bash
# 创建运行用户
useradd -r -s /bin/false webcraft

# 创建目录结构
mkdir -p /opt/webcraft/data/uploads
mkdir -p /etc/webcraft

# 设置权限
chown -R webcraft:webcraft /opt/webcraft
```

### 5. 上传二进制和配置

```bash
# 编译二进制（在开发机上执行）
# cd server && cargo build --release

# 上传二进制文件
scp target/release/webcraft-server user@server:/opt/webcraft/

# 上传配置文件
cp deploy/server.prod.toml /etc/webcraft/server.toml

# 设置权限
chmod +x /opt/webcraft/webcraft-server
chown webcraft:webcraft /opt/webcraft/webcraft-server
```

### 6. 修改配置

```bash
vim /etc/webcraft/server.toml
```

修改以下关键配置：
- `database.url` - 数据库连接串
- `redis.url` - Redis 连接串（含密码）
- `jwt.secret` - JWT 密钥

> 也可以通过环境变量 `/etc/webcraft/env` 覆盖配置。

### 7. 安装 systemd 服务

```bash
# 复制服务文件
cp deploy/webcraft.service /etc/systemd/system/

# 重新加载 systemd
systemctl daemon-reload

# 设置开机自启
systemctl enable webcraft

# 启动服务
systemctl start webcraft

# 查看状态
systemctl status webcraft

# 查看日志
journalctl -u webcraft -f
```

---

## Nginx 反向代理配置

生产环境建议使用 Nginx 作为反向代理，处理 HTTPS、Gzip 压缩、静态文件等。

### 示例配置

```nginx
server {
    listen 80;
    server_name your-domain.com;

    # HTTP 重定向到 HTTPS
    return 301 https://$server_name$request_uri;
}

server {
    listen 443 ssl http2;
    server_name your-domain.com;

    # SSL 证书
    ssl_certificate /etc/nginx/ssl/your-domain.crt;
    ssl_certificate_key /etc/nginx/ssl/your-domain.key;

    # SSL 安全配置
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_ciphers HIGH:!aNULL:!MD5;
    ssl_prefer_server_ciphers on;
    ssl_session_cache shared:SSL:10m;
    ssl_session_timeout 10m;

    # Gzip 压缩
    gzip on;
    gzip_vary on;
    gzip_min_length 1024;
    gzip_types text/plain text/css text/xml text/javascript application/json application/javascript application/xml+rss;

    # 上传文件大小限制
    client_max_body_size 50M;

    # API 反向代理
    location /api/ {
        proxy_pass http://127.0.0.1:18080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;

        # 超时设置
        proxy_connect_timeout 30s;
        proxy_send_timeout 60s;
        proxy_read_timeout 60s;

        # 缓冲
        proxy_buffering on;
        proxy_buffer_size 4k;
        proxy_buffers 8 4k;
    }

    # 上传文件访问
    location /uploads/ {
        alias /opt/webcraft/data/uploads/;
        expires 30d;
        add_header Cache-Control "public, immutable";
    }

    # 健康检查
    location /healthz {
        proxy_pass http://127.0.0.1:18080/healthz;
        access_log off;
    }

    # 静态文件（前端）
    location / {
        root /opt/webcraft/data/dist;
        try_files $uri $uri/ /index.html;

        # 静态资源缓存
        location ~* \.(js|css|png|jpg|jpeg|gif|ico|svg|woff|woff2|ttf|eot)$ {
            expires 30d;
            add_header Cache-Control "public, immutable";
        }
    }
}
```

---

## 配置说明

### 环境变量优先级

环境变量 > 配置文件 > 默认值

所有配置项都可以通过 `WC_` 前缀的环境变量覆盖：

| 环境变量 | 说明 | 默认值 |
|---------|------|--------|
| `WC_SERVER_HOST` | 监听地址 | 127.0.0.1 |
| `WC_SERVER_PORT` | 监听端口 | 18080 |
| `WC_SERVER_WORK_DIR` | 工作目录 | 配置文件所在目录 |
| `WC_DATABASE_URL` | 数据库连接串 | postgresql://postgres:postgres@localhost:5432/webcraft |
| `WC_DATABASE_MAX_CONNECTIONS` | 数据库最大连接数 | 10 |
| `WC_REDIS_URL` | Redis 连接串 | redis://127.0.0.1:6379/0 |
| `WC_REDIS_MAX_CONNECTIONS` | Redis 最大连接数 | 20 |
| `WC_JWT_SECRET` | JWT 密钥 | **请务必修改** |
| `WC_JWT_ACCESS_EXPIRE_MINUTES` | Access Token 过期（分钟） | 120 |
| `WC_JWT_REFRESH_EXPIRE_DAYS` | Refresh Token 过期（天） | 7 |
| `WC_LOG_LEVEL` | 日志级别 | info |
| `WC_LOG_JSON` | JSON 格式日志 | false |

### 配置文件结构

```
/etc/webcraft/
├── server.toml          # 主配置文件
└── env                  # 环境变量（可选，systemd 会加载）

/opt/webcraft/
├── webcraft-server      # 二进制文件
└── data/
    ├── uploads/         # 上传文件
    └── dist/            # 前端静态文件
```

---

## 运维操作

### 日常运维

```bash
# 查看服务状态
systemctl status webcraft          # systemd 方式
docker compose ps                   # Docker 方式

# 查看实时日志
journalctl -u webcraft -f           # systemd 方式
docker compose logs -f server       # Docker 方式

# 重启服务
systemctl restart webcraft          # systemd 方式
docker compose restart server       # Docker 方式
```

### 版本升级

#### Docker 方式
```bash
# 拉取最新代码
git pull

# 重新构建并启动
docker compose up -d --build server

# 确认服务正常
docker compose ps
curl http://localhost:18080/healthz
```

#### 裸机方式
```bash
# 备份二进制
cp /opt/webcraft/webcraft-server /opt/webcraft/webcraft-server.bak

# 上传新二进制
scp webcraft-server user@server:/tmp/
mv /tmp/webcraft-server /opt/webcraft/
chmod +x /opt/webcraft/webcraft-server
chown webcraft:webcraft /opt/webcraft/webcraft-server

# 重启服务
systemctl restart webcraft

# 验证
systemctl status webcraft
curl http://localhost:18080/healthz
```

### 数据库备份

```bash
# 备份
pg_dump -U webcraft -h localhost webcraft > backup_$(date +%Y%m%d).sql

# 恢复
psql -U webcraft -h localhost webcraft < backup_20240101.sql
```

### Redis 备份

```bash
# 触发持久化
redis-cli -a your_password BGSAVE

# 备份文件位置（默认）
/var/lib/redis/dump.rdb
```

### 数据清理

```bash
# 清理过期审计日志（保留 90 天）
DELETE FROM sys_audit_logs WHERE created_at < NOW() - INTERVAL '90 days';

# 清理已删除的文件记录（保留 30 天）
DELETE FROM sys_files WHERE deleted_at IS NOT NULL AND deleted_at < NOW() - INTERVAL '30 days';

# VACUUM 优化
vacuumdb -U webcraft -h localhost -d webcraft
```

---

## 常见问题

### 1. 服务启动失败：数据库连接超时

**检查项：**
- PostgreSQL 是否启动：`systemctl status postgresql`
- 连接串是否正确
- 防火墙是否开放 5432 端口
- 数据库用户权限是否正确

### 2. 登录后提示 "无效的 Token"

**检查项：**
- JWT_SECRET 是否正确配置
- 服务器时间是否准确（JWT 基于时间戳）
- Token 是否过期（默认 2 小时）

### 3. 上传文件失败

**检查项：**
- 上传目录是否存在且有写入权限
- 文件大小是否超限（默认 50MB）
- 文件类型是否在允许列表中
- 磁盘空间是否充足：`df -h`

### 4. Redis 连接失败

**检查项：**
- Redis 是否启动：`systemctl status redis-server`
- 密码是否正确
- 防火墙是否开放 6379 端口
- 连接串格式：`redis://:password@host:port/db`

### 5. 如何修改管理员密码

```bash
# 方式一：通过 API 登录后修改
# 方式二：直接在数据库中重置（不推荐）
psql -U webcraft -d webcraft
UPDATE sys_users SET password_hash = '<新的hash值>' WHERE username = 'admin';
```

### 6. 性能调优建议

- **数据库**：根据服务器内存调整 `shared_buffers`（通常为内存的 25%）
- **连接池**：数据库连接数 = CPU 核心数 * 2 + 磁盘数
- **Redis**：开启 AOF 持久化，设置合理的内存上限和淘汰策略
- **Nginx**：开启 `sendfile`、`tcp_nopush`、`tcp_nodelay`
- **操作系统**：调整 `ulimit -n`（建议 65535）

### 7. 安全加固建议

1. 修改所有默认密码（数据库、Redis、管理员账号）
2. 使用 HTTPS（Let's Encrypt 免费证书）
3. 配置防火墙，只开放必要端口（80, 443）
4. 定期更新系统和依赖
5. 开启日志审计，定期检查审计日志
6. 数据库和文件定期备份到异地存储
7. 使用专用的低权限运行用户

---

## 端口说明

| 端口 | 服务 | 说明 |
|------|------|------|
| 18080 | webcraft-server | 应用服务（生产环境建议不直接暴露） |
| 5432 | PostgreSQL | 数据库（生产环境建议只监听本地） |
| 6379 | Redis | 缓存（生产环境建议只监听本地） |
| 80/443 | Nginx | 反向代理入口（对外暴露） |

---

## 默认账号

| 用户名 | 密码 | 角色 | 说明 |
|--------|------|------|------|
| admin | admin123 | 超级管理员 | 首次启动后请立即修改密码 |

> ⚠️ **安全警告**：生产环境必须修改默认管理员密码！
