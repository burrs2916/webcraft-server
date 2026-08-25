#!/bin/bash
# ============================================================
# webcraft-server 本地推送部署脚本
#
# 功能：
#   1. 打包本地源码（排除 target、.git 等）
#   2. 上传到远程服务器
#   3. 触发服务器端自动部署脚本
#   4. 实时显示部署进度
#
# 使用方法：
#   1. 复制 .deploy.env.example 为 .deploy.env 并配置
#   2. 运行 ./deploy-push.sh
#
# 环境变量配置（.deploy.env）：
#   DEPLOY_HOST=your-server-ip         # 服务器地址
#   DEPLOY_USER=root                    # SSH 用户名
#   DEPLOY_PORT=22                      # SSH 端口
#   DEPLOY_KEY=~/.ssh/id_rsa            # SSH 密钥路径
#   DEPLOY_REMOTE_DIR=/opt/webcraft/deploy  # 远程部署目录
# ============================================================

set -euo pipefail

# ====== 配置 ======
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# 加载环境变量
if [[ -f "$SCRIPT_DIR/.deploy.env" ]]; then
    source "$SCRIPT_DIR/.deploy.env"
elif [[ -f "$PROJECT_ROOT/.deploy.env" ]]; then
    source "$PROJECT_ROOT/.deploy.env"
fi

# 默认值
DEPLOY_HOST="${DEPLOY_HOST:-}"
DEPLOY_USER="${DEPLOY_USER:-root}"
DEPLOY_PORT="${DEPLOY_PORT:-22}"
DEPLOY_KEY="${DEPLOY_KEY:-~/.ssh/id_rsa}"
DEPLOY_REMOTE_DIR="${DEPLOY_REMOTE_DIR:-/opt/webcraft/deploy}"
ARCHIVE_NAME="webcraft-server-src-$(date +%Y%m%d_%H%M%S).tar.gz"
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
log_step()    { echo -e "\n${CYAN}>>> $1${NC}"; }

# ====== 检查配置 ======
if [[ -z "$DEPLOY_HOST" ]]; then
    log_error "未配置服务器地址 DEPLOY_HOST"
    log_info "请创建配置文件: $SCRIPT_DIR/.deploy.env"
    log_info "内容示例："
    cat <<'EOF'
DEPLOY_HOST=your-server-ip
DEPLOY_USER=root
DEPLOY_PORT=22
DEPLOY_KEY=~/.ssh/id_rsa
EOF
    exit 1
fi

# 展开 ~ 路径
DEPLOY_KEY="${DEPLOY_KEY/#\~/$HOME}"

log_info "目标服务器: ${DEPLOY_USER}@${DEPLOY_HOST}:${DEPLOY_PORT}"
log_info "远程目录: $DEPLOY_REMOTE_DIR"

# ====== Step 1: 打包源码 ======
log_step "Step 1/4 - 打包源码..."

TEMP_DIR=$(mktemp -d)
ARCHIVE_PATH="${TEMP_DIR}/${ARCHIVE_NAME}"

log_info "打包路径: $PROJECT_ROOT"
log_info "输出文件: $ARCHIVE_NAME"

cd "$PROJECT_ROOT"

tar -czf "$ARCHIVE_PATH" \
    --exclude='target' \
    --exclude='.git' \
    --exclude='.github' \
    --exclude='node_modules' \
    --exclude='dist' \
    --exclude='*.log' \
    --exclude='.DS_Store' \
    --exclude='data' \
    --exclude='uploads' \
    .

ARCHIVE_SIZE=$(du -h "$ARCHIVE_PATH" | cut -f1)
log_success "打包完成，大小: $ARCHIVE_SIZE"

# ====== Step 2: 上传到服务器 ======
log_step "Step 2/4 - 上传到服务器..."

# 确保远程目录存在
ssh -p "$DEPLOY_PORT" -i "$DEPLOY_KEY" -o StrictHostKeyChecking=no \
    "${DEPLOY_USER}@${DEPLOY_HOST}" \
    "mkdir -p '$DEPLOY_REMOTE_DIR'"

# 上传文件
scp -P "$DEPLOY_PORT" -i "$DEPLOY_KEY" -o StrictHostKeyChecking=no \
    "$ARCHIVE_PATH" \
    "${DEPLOY_USER}@${DEPLOY_HOST}:${DEPLOY_REMOTE_DIR}/"

log_success "上传完成"

# 清理本地临时文件
rm -rf "$TEMP_DIR"

# ====== Step 3: 触发远程部署 ======
log_step "Step 3/4 - 触发远程部署..."

REMOTE_SCRIPT="$DEPLOY_REMOTE_DIR/deploy-server.sh"
REMOTE_ARCHIVE="$DEPLOY_REMOTE_DIR/$ARCHIVE_NAME"

# 检查部署脚本是否存在
if ! ssh -p "$DEPLOY_PORT" -i "$DEPLOY_KEY" -o StrictHostKeyChecking=no \
    "${DEPLOY_USER}@${DEPLOY_HOST}" \
    "test -f '$REMOTE_SCRIPT'" 2>/dev/null; then
    log_warn "服务器端未找到部署脚本，首次部署需要先上传"
    log_info "正在上传部署脚本..."
    scp -P "$DEPLOY_PORT" -i "$DEPLOY_KEY" -o StrictHostKeyChecking=no \
        "$SCRIPT_DIR/deploy-server.sh" \
        "${DEPLOY_USER}@${DEPLOY_HOST}:${REMOTE_SCRIPT}"
    ssh -p "$DEPLOY_PORT" -i "$DEPLOY_KEY" -o StrictHostKeyChecking=no \
        "${DEPLOY_USER}@${DEPLOY_HOST}" \
        "chmod +x '$REMOTE_SCRIPT'"
    log_success "部署脚本已上传"
fi

# 执行远程部署
log_info "开始远程编译和部署（首次可能需要较长时间，请耐心等待）..."
echo ""

ssh -p "$DEPLOY_PORT" -i "$DEPLOY_KEY" -o StrictHostKeyChecking=no -t \
    "${DEPLOY_USER}@${DEPLOY_HOST}" \
    "chmod +x '$REMOTE_SCRIPT' && '$REMOTE_SCRIPT' '$REMOTE_ARCHIVE'"

DEPLOY_EXIT_CODE=$?

# ====== Step 4: 结果 ======
log_step "Step 4/4 - 部署结果"

if [[ $DEPLOY_EXIT_CODE -eq 0 ]]; then
    log_success "=============================================="
    log_success "  部署成功！"
    log_success "  服务器: $DEPLOY_HOST"
    log_success "  源码包: $ARCHIVE_NAME"
    log_success "=============================================="
else
    log_error "=============================================="
    log_error "  部署失败！"
    log_error "  退出码: $DEPLOY_EXIT_CODE"
    log_error "=============================================="
    log_info "排查建议："
    log_info "  1. 登录服务器查看编译日志: ssh $DEPLOY_HOST"
    log_info "  2. 查看编译日志: tail -100 $DEPLOY_REMOTE_DIR/build.log"
    log_info "  3. 查看服务日志: journalctl -u webcraft -n 100"
    exit $DEPLOY_EXIT_CODE
fi

echo ""
log_info "快速验证命令："
log_info "  curl http://${DEPLOY_HOST}:18080/healthz"
log_info "  ssh ${DEPLOY_USER}@${DEPLOY_HOST} 'systemctl status webcraft'"
echo ""

exit 0
