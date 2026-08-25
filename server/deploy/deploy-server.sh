#!/bin/bash
# ============================================================
# webcraft-server 服务器端自动部署脚本
#
# 功能：
#   1. 解压上传的源码包
#   2. 自动编译（cargo build --release）
#   3. 备份当前版本
#   4. 平滑重启服务
#   5. 健康检查验证
#
# 使用方法：
#   ./deploy-server.sh [源码包路径]
#
# 示例：
#   ./deploy-server.sh /tmp/webcraft-server.tar.gz
# ============================================================

set -euo pipefail

# ====== 配置 ======
APP_NAME="webcraft-server"
APP_DIR="/opt/webcraft"
DEPLOY_DIR="/opt/webcraft/deploy"
BACKUP_DIR="/opt/webcraft/backups"
DATA_DIR="/opt/webcraft/data"
CONFIG_FILE="/etc/webcraft/server.toml"
SERVICE_NAME="webcraft"
BUILD_LOG="${DEPLOY_DIR}/build.log"
MAX_BACKUPS=5
# ==================

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

log_info()    { echo -e "${BLUE}[INFO]${NC} $1"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $1"; }
log_warn()    { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error()   { echo -e "${RED}[ERROR]${NC} $1"; }

# 检查是否为 root
if [[ $EUID -ne 0 ]]; then
    log_warn "建议使用 root 或具有 sudo 权限的用户运行"
fi

# 创建必要目录
mkdir -p "$APP_DIR" "$DEPLOY_DIR" "$BACKUP_DIR" "$DATA_DIR" "$(dirname "$CONFIG_FILE")"

# 时间戳
TIMESTAMP=$(date +%Y%m%d_%H%M%S)
log_info "部署开始时间: $TIMESTAMP"

# ====== 1. 获取源码包 ======
SOURCE_ARCHIVE="${1:-}"

if [[ -z "$SOURCE_ARCHIVE" ]]; then
    # 如果没有指定源码包，尝试使用 deploy 目录中最新的 tar.gz
    LATEST_ARCHIVE=$(ls -t "$DEPLOY_DIR"/*.tar.gz 2>/dev/null | head -1 || true)
    if [[ -z "$LATEST_ARCHIVE" ]]; then
        log_error "未找到源码包，请指定源码包路径或将 .tar.gz 放到 $DEPLOY_DIR 目录"
        exit 1
    fi
    SOURCE_ARCHIVE="$LATEST_ARCHIVE"
    log_info "自动使用最新源码包: $(basename "$SOURCE_ARCHIVE")"
fi

if [[ ! -f "$SOURCE_ARCHIVE" ]]; then
    log_error "源码包不存在: $SOURCE_ARCHIVE"
    exit 1
fi

log_info "源码包: $SOURCE_ARCHIVE"

# ====== 2. 解压源码 ======
BUILD_DIR="${DEPLOY_DIR}/build_${TIMESTAMP}"
mkdir -p "$BUILD_DIR"

log_info "解压源码到: $BUILD_DIR"
tar -xzf "$SOURCE_ARCHIVE" -C "$BUILD_DIR"

# 找到 server 目录（支持直接解压和带子目录解压）
SERVER_SRC_DIR="$BUILD_DIR"
if [[ -d "$BUILD_DIR/server" ]]; then
    SERVER_SRC_DIR="$BUILD_DIR/server"
elif [[ -d "$BUILD_DIR/web-craft/server" ]]; then
    SERVER_SRC_DIR="$BUILD_DIR/web-craft/server"
fi

if [[ ! -f "$SERVER_SRC_DIR/Cargo.toml" ]]; then
    log_error "未找到 Cargo.toml，源码包结构不正确"
    log_error "期望在以下位置找到 server/Cargo.toml:"
    log_error "  - $BUILD_DIR/server/Cargo.toml"
    log_error "  - $BUILD_DIR/Cargo.toml"
    exit 1
fi

log_success "源码解压完成"

# ====== 3. 编译 ======
log_info "开始编译（release 模式）..."
log_info "编译日志: $BUILD_LOG"

cd "$SERVER_SRC_DIR"

# 开始计时
START_TIME=$(date +%s)

if ! cargo build --release > "$BUILD_LOG" 2>&1; then
    log_error "编译失败！查看日志: tail -50 $BUILD_LOG"
    echo ""
    tail -50 "$BUILD_LOG"
    exit 1
fi

END_TIME=$(date +%s)
BUILD_DURATION=$((END_TIME - START_TIME))
log_success "编译完成，耗时: ${BUILD_DURATION}秒"

# ====== 4. 备份当前版本 ======
if [[ -f "$APP_DIR/$APP_NAME" ]]; then
    BACKUP_FILE="$BACKUP_DIR/${APP_NAME}_${TIMESTAMP}.bak"
    log_info "备份当前版本到: $BACKUP_FILE"
    cp "$APP_DIR/$APP_NAME" "$BACKUP_FILE"

    # 清理旧备份，只保留最近 N 个
    BACKUP_COUNT=$(ls -1 "$BACKUP_DIR"/*.bak 2>/dev/null | wc -l)
    if [[ "$BACKUP_COUNT" -gt "$MAX_BACKUPS" ]]; then
        log_info "清理旧备份（保留最近 $MAX_BACKUPS 个）..."
        ls -t "$BACKUP_DIR"/*.bak 2>/dev/null | tail -n +$((MAX_BACKUPS + 1)) | xargs -r rm -f
    fi
fi

# ====== 5. 部署新版本 ======
log_info "部署新版本..."
cp "$SERVER_SRC_DIR/target/release/$APP_NAME" "$APP_DIR/$APP_NAME"
chmod +x "$APP_DIR/$APP_NAME"

# 如果配置文件不存在，使用示例配置
if [[ ! -f "$CONFIG_FILE" ]]; then
    log_warn "配置文件不存在，从示例复制"
    if [[ -f "$SERVER_SRC_DIR/deploy/server.prod.toml" ]]; then
        cp "$SERVER_SRC_DIR/deploy/server.prod.toml" "$CONFIG_FILE"
    elif [[ -f "$SERVER_SRC_DIR/server.toml.example" ]]; then
        cp "$SERVER_SRC_DIR/server.toml.example" "$CONFIG_FILE"
    fi
    log_warn "请修改配置文件: $CONFIG_FILE"
fi

# ====== 6. 重启服务 ======
log_info "重启服务..."

# 检测服务管理方式（systemd 或 直接运行）
if command -v systemctl &> /dev/null && systemctl list-unit-files "$SERVICE_NAME.service" &> /dev/null; then
    # systemd 方式
    log_info "使用 systemd 重启服务"
    systemctl restart "$SERVICE_NAME"
    sleep 2

    if systemctl is-active --quiet "$SERVICE_NAME"; then
        log_success "服务启动成功"
    else
        log_error "服务启动失败！查看日志: journalctl -u $SERVICE_NAME -n 50"
        journalctl -u "$SERVICE_NAME" -n 30 --no-pager || true

        # 回滚到上一个版本
        if [[ -f "${BACKUP_FILE:-}" ]]; then
            log_warn "尝试回滚到上一个版本..."
            cp "$BACKUP_FILE" "$APP_DIR/$APP_NAME"
            systemctl restart "$SERVICE_NAME"
            if systemctl is-active --quiet "$SERVICE_NAME"; then
                log_success "回滚成功，服务已恢复"
            else
                log_error "回滚也失败了，请手动排查"
            fi
        fi
        exit 1
    fi
else
    # 直接运行方式（先杀掉旧进程）
    log_info "使用直接方式重启服务"
    pkill -f "$APP_NAME" 2>/dev/null || true
    sleep 1

    # 启动新进程
    nohup "$APP_DIR/$APP_NAME" \
        --config "$CONFIG_FILE" \
        --work-dir "$DATA_DIR" \
        > "$APP_DIR/app.log" 2>&1 &

    PID=$!
    echo $PID > "$APP_DIR/app.pid"
    sleep 2

    if kill -0 "$PID" 2>/dev/null; then
        log_success "服务启动成功 (PID: $PID)"
    else
        log_error "服务启动失败！查看日志: tail -50 $APP_DIR/app.log"
        tail -30 "$APP_DIR/app.log" || true
        exit 1
    fi
fi

# ====== 7. 健康检查 ======
log_info "执行健康检查..."

# 从配置文件读取端口
PORT=18080
if [[ -f "$CONFIG_FILE" ]]; then
    CONFIG_PORT=$(grep -E '^port\s*=' "$CONFIG_FILE" 2>/dev/null | head -1 | sed 's/.*=\s*//' | tr -d ' "' || true)
    if [[ -n "$CONFIG_PORT" ]]; then
        PORT="$CONFIG_PORT"
    fi
fi

HEALTH_URL="http://127.0.0.1:${PORT}/healthz"
MAX_RETRIES=15
RETRY_COUNT=0

while [[ $RETRY_COUNT -lt $MAX_RETRIES ]]; do
    if curl -sf "$HEALTH_URL" > /dev/null 2>&1; then
        HEALTH_STATUS=$(curl -sf "$HEALTH_URL" 2>/dev/null || echo "{}")
        log_success "健康检查通过"
        log_info "服务状态: $HEALTH_STATUS"
        break
    fi
    RETRY_COUNT=$((RETRY_COUNT + 1))
    log_info "等待服务就绪... ($RETRY_COUNT/$MAX_RETRIES)"
    sleep 2
done

if [[ $RETRY_COUNT -ge $MAX_RETRIES ]]; then
    log_error "健康检查超时（${MAX_RETRIES}次重试后仍失败）"
    exit 1
fi

# ====== 8. 清理构建目录 ======
log_info "清理构建目录..."
rm -rf "$BUILD_DIR"
rm -f "$SOURCE_ARCHIVE"

# ====== 完成 ======
TOTAL_DURATION=$(($(date +%s) - START_TIME))
echo ""
log_success "=============================================="
log_success "  部署完成！"
log_success "  版本: $TIMESTAMP"
log_success "  总耗时: ${TOTAL_DURATION}秒"
log_success "  服务地址: http://127.0.0.1:${PORT}"
log_success "  健康检查: ${HEALTH_URL}"
log_success "=============================================="
echo ""

exit 0
