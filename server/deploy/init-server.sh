#!/bin/bash
# ============================================================
# webcraft-server 服务器环境一键初始化脚本
#
# 功能：
#   1. 系统基础配置（时区、hostname、文件描述符等）
#   2. 安装基础工具（curl, wget, git, build-essential 等）
#   3. 安装 Rust 工具链
#   4. 安装 Docker & Docker Compose
#   5. 安装 PostgreSQL
#   6. 安装 Redis
#   7. 配置防火墙
#   8. 创建运行用户和目录结构
#
# 使用方法（在服务器上执行）：
#   chmod +x init-server.sh
#   ./init-server.sh
#
# 支持的系统：
#   - Ubuntu 20.04 / 22.04 / 24.04
#   - Debian 11 / 12
#   - CentOS 8+ / Rocky Linux / AlmaLinux（部分支持）
# ============================================================

set -euo pipefail

# ====== 配置 ======
APP_NAME="webcraft"
APP_USER="webcraft"
APP_DIR="/opt/webcraft"
CONFIG_DIR="/etc/webcraft"
POSTGRES_VERSION="16"
REDIS_VERSION="7"
TIMEZONE="Asia/Shanghai"
# ==================

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log_info()    { echo -e "${BLUE}[INFO]${NC} $1"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $1"; }
log_warn()    { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error()   { echo -e "${RED}[ERROR]${NC} $1"; }
log_step()    { echo -e "\n${CYAN}========== $1 ==========${NC}"; }

# 检查是否为 root
if [[ $EUID -ne 0 ]]; then
    log_error "请使用 root 用户运行此脚本"
    log_info "可以使用: sudo $0"
    exit 1
fi

# 检测系统
detect_os() {
    if [[ -f /etc/os-release ]]; then
        . /etc/os-release
        OS_NAME="$ID"
        OS_VERSION="$VERSION_ID"
    else
        log_error "无法检测操作系统"
        exit 1
    fi

    log_info "检测到系统: $OS_NAME $OS_VERSION"
}

detect_os

# 包管理器自动检测
if command -v apt &> /dev/null; then
    PKG_MANAGER="apt"
elif command -v yum &> /dev/null; then
    PKG_MANAGER="yum"
elif command -v dnf &> /dev/null; then
    PKG_MANAGER="dnf"
else
    log_error "不支持的包管理器"
    exit 1
fi

log_info "包管理器: $PKG_MANAGER"

# ====== Step 1: 系统基础配置 ======
log_step "Step 1/8 - 系统基础配置"

# 设置时区
log_info "设置时区为 $TIMEZONE"
timedatectl set-timezone "$TIMEZONE" || true

# 设置文件描述符限制
log_info "配置文件描述符限制"
cat > /etc/security/limits.d/webcraft.conf <<'EOF'
* soft nofile 65535
* hard nofile 65535
* soft nproc 4096
* hard nproc 4096
EOF

# 内核优化
log_info "配置内核参数"
cat > /etc/sysctl.d/99-webcraft.conf <<'EOF'
# TCP 优化
net.core.somaxconn = 65535
net.core.netdev_max_backlog = 32768
net.ipv4.tcp_max_syn_backlog = 65535
net.ipv4.tcp_fin_timeout = 30
net.ipv4.tcp_tw_reuse = 1
net.ipv4.tcp_keepalive_time = 600
net.ipv4.tcp_keepalive_intvl = 30
net.ipv4.tcp_keepalive_probes = 3

# 文件系统
fs.file-max = 655350
fs.inotify.max_user_watches = 524288

# 虚拟内存
vm.swappiness = 10
vm.dirty_ratio = 20
vm.dirty_background_ratio = 5
EOF

sysctl -p /etc/sysctl.d/99-webcraft.conf > /dev/null 2>&1 || true

log_success "系统基础配置完成"

# ====== Step 2: 安装基础工具 ======
log_step "Step 2/8 - 安装基础工具"

if [[ "$PKG_MANAGER" == "apt" ]]; then
    export DEBIAN_FRONTEND=noninteractive
    apt update -qq
    apt install -y -qq \
        curl wget git htop vim tmux \
        build-essential pkg-config \
        libssl-dev libpq-dev \
        ca-certificates gnupg lsb-release \
        jq unzip zip \
        > /dev/null 2>&1
else
    $PKG_MANAGER install -y -q epel-release 2>/dev/null || true
    $PKG_MANAGER groupinstall -y -q "Development Tools" 2>/dev/null || true
    $PKG_MANAGER install -y -q \
        curl wget git htop vim \
        openssl-devel postgresql-devel \
        jq unzip zip \
        > /dev/null 2>&1
fi

log_success "基础工具安装完成"

# ====== Step 3: 安装 Rust ======
log_step "Step 3/8 - 安装 Rust 工具链"

if command -v rustc &> /dev/null; then
    RUST_VERSION=$(rustc --version | awk '{print $2}')
    log_info "Rust 已安装: $RUST_VERSION"
    log_info "更新到最新版本..."
    rustup update stable > /dev/null 2>&1 || true
else
    log_info "正在安装 Rust（首次安装可能需要几分钟）..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal > /dev/null 2>&1

    # 加载环境
    source "$HOME/.cargo/env"

    # 配置国内镜像（可选加速）
    if [[ ! -d "$HOME/.cargo" ]]; then
        mkdir -p "$HOME/.cargo"
    fi
fi

# 配置 crates.io 国内镜像（加速下载）
CARGO_CONFIG="$HOME/.cargo/config.toml"
if [[ ! -f "$CARGO_CONFIG" ]]; then
    log_info "配置 crates.io 国内镜像源..."
    cat > "$CARGO_CONFIG" <<'EOF'
[source.crates-io]
replace-with = 'rsproxy'

[source.rsproxy]
registry = "https://rsproxy.cn/crates.io-index"

[registries.rsproxy]
index = "https://rsproxy.cn/crates.io-index"

[net]
git-fetch-with-cli = true
EOF
fi

RUST_VERSION=$(rustc --version 2>/dev/null | awk '{print $2}' || echo "unknown")
log_success "Rust 安装完成: $RUST_VERSION"

# ====== Step 4: 安装 Docker & Docker Compose ======
log_step "Step 4/8 - 安装 Docker & Docker Compose"

if command -v docker &> /dev/null; then
    DOCKER_VERSION=$(docker --version | awk '{print $3}' | sed 's/,//')
    log_info "Docker 已安装: $DOCKER_VERSION"
else
    log_info "正在安装 Docker..."

    if [[ "$PKG_MANAGER" == "apt" ]]; then
        # 官方脚本安装（更可靠）
        curl -fsSL https://get.docker.com | sh > /dev/null 2>&1
    else
        curl -fsSL https://get.docker.com | sh > /dev/null 2>&1
    fi

    # 启动 Docker
    systemctl enable docker
    systemctl start docker
fi

# Docker Compose v2
if docker compose version &> /dev/null; then
    COMPOSE_VERSION=$(docker compose version | awk '{print $4}' | sed 's/,//')
    log_info "Docker Compose 已安装: $COMPOSE_VERSION"
else
    log_info "Docker Compose 未安装或版本过旧"
fi

DOCKER_VERSION=$(docker --version 2>/dev/null | awk '{print $3}' | sed 's/,//' || echo "unknown")
log_success "Docker 安装完成: $DOCKER_VERSION"

# ====== Step 5: 安装 PostgreSQL ======
log_step "Step 5/8 - 安装 PostgreSQL $POSTGRES_VERSION"

if command -v psql &> /dev/null; then
    PG_VERSION=$(psql --version | awk '{print $3}' | cut -d. -f1)
    log_info "PostgreSQL 已安装: $PG_VERSION"
else
    log_info "正在安装 PostgreSQL $POSTGRES_VERSION..."

    if [[ "$PKG_MANAGER" == "apt" ]]; then
        # 安装 PostgreSQL
        apt install -y -qq postgresql postgresql-contrib > /dev/null 2>&1
    else
        $PKG_MANAGER install -y -q postgresql-server postgresql-contrib > /dev/null 2>&1
        postgresql-setup --initdb 2>/dev/null || true
    fi

    # 启动并设置开机自启
    systemctl enable postgresql
    systemctl start postgresql
fi

log_success "PostgreSQL 安装完成"

# ====== Step 6: 安装 Redis ======
log_step "Step 6/8 - 安装 Redis $REDIS_VERSION"

if command -v redis-server &> /dev/null; then
    REDIS_VERSION=$(redis-server --version | awk '{print $3}' | cut -d= -f2 | cut -dv -f1)
    log_info "Redis 已安装: $REDIS_VERSION"
else
    log_info "正在安装 Redis..."

    if [[ "$PKG_MANAGER" == "apt" ]]; then
        apt install -y -qq redis-server > /dev/null 2>&1
    else
        $PKG_MANAGER install -y -q redis > /dev/null 2>&1
    fi

    # 启动并设置开机自启
    systemctl enable redis-server 2>/dev/null || systemctl enable redis 2>/dev/null || true
    systemctl start redis-server 2>/dev/null || systemctl start redis 2>/dev/null || true
fi

log_success "Redis 安装完成"

# ====== Step 7: 防火墙配置 ======
log_step "Step 7/8 - 防火墙配置"

if command -v ufw &> /dev/null; then
    log_info "配置 UFW 防火墙"
    ufw allow 22/tcp     # SSH
    ufw allow 80/tcp     # HTTP
    ufw allow 443/tcp    # HTTPS
    # 18080 不对外开放，通过 Nginx 反代
    echo "y" | ufw enable > /dev/null 2>&1 || true
elif command -v firewall-cmd &> /dev/null; then
    log_info "配置 firewalld"
    firewall-cmd --permanent --add-service=ssh > /dev/null 2>&1 || true
    firewall-cmd --permanent --add-service=http > /dev/null 2>&1 || true
    firewall-cmd --permanent --add-service=https > /dev/null 2>&1 || true
    firewall-cmd --reload > /dev/null 2>&1 || true
else
    log_warn "未检测到防火墙，跳过配置"
fi

log_success "防火墙配置完成"

# ====== Step 8: 创建运行用户和目录 ======
log_step "Step 8/8 - 创建运行环境"

# 创建运行用户
if ! id "$APP_USER" &> /dev/null; then
    log_info "创建运行用户: $APP_USER"
    useradd -r -s /bin/false -d "$APP_DIR" "$APP_USER"
fi

# 创建目录结构
log_info "创建目录结构"
mkdir -p "$APP_DIR"
mkdir -p "$APP_DIR/data/uploads"
mkdir -p "$APP_DIR/data/dist"
mkdir -p "$APP_DIR/deploy"
mkdir -p "$APP_DIR/backups"
mkdir -p "$CONFIG_DIR"

# 设置权限
chown -R "$APP_USER:$APP_USER" "$APP_DIR"
chmod 755 "$APP_DIR"

log_success "运行环境创建完成"

# ====== 完成 ======
echo ""
echo -e "${GREEN}==========================================================${NC}"
echo -e "${GREEN}  服务器环境初始化完成！${NC}"
echo -e "${GREEN}==========================================================${NC}"
echo ""
echo "已安装组件："
echo "  - Rust:          $(rustc --version 2>/dev/null | awk '{print $2}' || echo '未安装')"
echo "  - Docker:        $(docker --version 2>/dev/null | awk '{print $3}' | sed 's/,//' || echo '未安装')"
echo "  - PostgreSQL:    $(psql --version 2>/dev/null | awk '{print $3}' || echo '未安装')"
echo "  - Redis:         $(redis-server --version 2>/dev/null | awk '{print $3}' | cut -d= -f2 || echo '未安装')"
echo ""
echo "目录结构："
echo "  $APP_DIR/           # 应用根目录"
echo "    ├── data/         # 数据目录（上传文件、静态文件）"
echo "    ├── deploy/       # 部署目录（源码上传位置）"
echo "    └── backups/      # 版本备份目录"
echo "  $CONFIG_DIR/     # 配置文件目录"
echo ""
echo -e "${YELLOW}下一步操作：${NC}"
echo "  1. 设置 PostgreSQL 数据库和用户"
echo "     su - postgres -c \"createuser webcraft\""
echo "     su - postgres -c \"createdb webcraft -O webcraft\""
echo "     su - postgres -c \\\"alter user webcraft with password 'your_password'\\\""
echo ""
echo "  2. 设置 Redis 密码"
echo "     redis-cli CONFIG SET requirepass your_password"
echo "     echo 'requirepass your_password' >> /etc/redis/redis.conf"
echo ""
echo "  3. 在本地执行部署脚本上传代码"
echo "     ./deploy/deploy-push.sh"
echo ""

exit 0
