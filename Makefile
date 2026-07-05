# 项目名称
NAME = dping-server
CLI_NAME = dping-cli
# 编译输出目录
DIST_DIR = dist

# 版本号（从 Cargo.toml 读取）
VERSION = $(shell grep '^version = "' Cargo.toml | head -1 | sed 's/.*"\(.*\)".*/\1/')

# 目标平台
TARGET_WIN64 = x86_64-pc-windows-gnu
TARGET_WIN_ARM64 = aarch64-pc-windows-msvc
TARGET_MACOS_AMD64 = x86_64-apple-darwin
TARGET_MACOS_ARM64 = aarch64-apple-darwin
TARGET_LINUX_AMD64 = x86_64-unknown-linux-musl
TARGET_LINUX_ARM64 = aarch64-unknown-linux-musl

# 链接器配置 (macOS 交叉编译所需)
LINKER_WIN64 = x86_64-w64-mingw32-gcc
LINKER_LINUX_AMD64 = x86_64-linux-musl-gcc
LINKER_LINUX_ARM64 = aarch64-linux-musl-gcc

# Ansible 部署配置
ANSIBLE_INVENTORY = /Users/onion/ansible/vps.ini
ANSIBLE_PLAYBOOK = /Users/onion/ansible/dist-dping.yaml

# 颜色定义
BLUE = \033[1;34m
GREEN = \033[1;32m
YELLOW = \033[1;33m
RESET = \033[0m

.PHONY: all help clean setup set-version build-all \
	windows-x64 windows-arm64 \
	macos-x64 macos-arm64 server-macos-arm64 \
	linux-amd64 linux-arm64 server-linux-amd64 server-linux-arm64 \
	check-version dist distdir

all: server-macos-arm64

# 显示当前版本
check-version:
	@echo "$(YELLOW)当前版本: $(VERSION)$(RESET)"

# 编译前自动更新 Cargo.toml 版本为当前日期 (YYYY.mm.dd)
# 同时更新 [package] 和 [workspace.package] 中的版本号
set-version:
	@VER=$$(date "+%Y.%-m.%-d") && \
	sed -i '' 's/^version = "[^"]*"/version = "'$$VER'"/g' Cargo.toml && \
	echo "$(GREEN)版本已更新为: $$VER$(RESET)"

help:
	@echo "$(BLUE)dping 编译脚本$(RESET)"
	@echo "========================"
	@echo "当前版本: $(VERSION)"
	@echo ""
	@echo "默认命令:"
	@echo "  $(GREEN)make$(RESET)                  - 编译 macOS ARM64 服务器端 (快速开发)"
	@echo ""
	@echo "可用命令:"
	@echo "  $(GREEN)make setup$(RESET)            - 安装所需的 Rust target"
	@echo "  $(GREEN)make set-version$(RESET)      - 更新版本号为当前时间"
	@echo "  $(GREEN)make build-all$(RESET)        - 编译所有平台版本 (server + cli)"
	@echo "  $(GREEN)make build-linux$(RESET)      - 编译 Linux 版本 (amd64 + arm64)"
	@echo "  $(GREEN)make build-macos$(RESET)      - 编译 macOS 版本 (amd64 + arm64)"
	@echo "  $(GREEN)make build-windows$(RESET)    - 编译 Windows 版本 (amd64)"
	@echo ""
	@echo "单平台编译 (同时编译 dping-server 和 dping-cli):"
	@echo "  $(GREEN)make linux-amd64$(RESET)      - Linux AMD64 (musl)"
	@echo "  $(GREEN)make linux-arm64$(RESET)      - Linux ARM64 (musl)"
	@echo "  $(GREEN)make macos-x64$(RESET)        - macOS x64"
	@echo "  $(GREEN)make macos-arm64$(RESET)      - macOS ARM64 (server + cli)"
	@echo "  $(GREEN)make windows-x64$(RESET)      - Windows x64"
	@echo ""
	@echo "仅服务器端编译:"
	@echo "  $(GREEN)make server-linux-amd64$(RESET) - Linux AMD64 仅服务器端"
	@echo "  $(GREEN)make server-linux-arm64$(RESET) - Linux ARM64 仅服务器端"
	@echo "  $(GREEN)make server-macos-arm64$(RESET) - macOS ARM64 仅服务器端"
	@echo ""
	@echo "发布:"
	@echo "  $(GREEN)make dist$(RESET)             - 编译 Linux AMD64/ARM64 + macOS ARM64 + Ansible 部署"
	@echo ""
	@echo "其他:"
	@echo "  $(GREEN)make clean$(RESET)            - 清理编译产物"
	@echo "  $(GREEN)make check-version$(RESET)    - 显示当前版本"

setup:
	@echo "$(BLUE)正在安装目标平台支持...$(RESET)"
	rustup target add $(TARGET_WIN64) $(TARGET_MACOS_AMD64) $(TARGET_MACOS_ARM64) $(TARGET_LINUX_AMD64) $(TARGET_LINUX_ARM64)

clean:
	@echo "$(BLUE)正在清理...$(RESET)"
	cargo clean
	rm -rf $(DIST_DIR)

# 创建输出目录 (不能用 $(DIST_DIR) 作为目标名，否则与 dist 目标冲突)
distdir:
	@mkdir -p $(DIST_DIR)

# Linux 编译 (cp 到 dist，ansible 需要实际文件)
linux-amd64: distdir
	@echo "$(BLUE)正在编译 Linux AMD64 (Static Musl)...$(RESET)"
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=$(LINKER_LINUX_AMD64) \
	AR=x86_64-linux-musl-ar \
	cargo build --release --target $(TARGET_LINUX_AMD64) -p $(NAME) -p $(CLI_NAME)
	cp target/$(TARGET_LINUX_AMD64)/release/$(NAME) $(DIST_DIR)/$(NAME)-linux-amd64-$(VERSION)
	cp target/$(TARGET_LINUX_AMD64)/release/$(CLI_NAME) $(DIST_DIR)/$(CLI_NAME)-linux-amd64-$(VERSION)
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-linux-amd64-$(VERSION) 和 $(CLI_NAME)-linux-amd64-$(VERSION)$(RESET)"

linux-arm64: distdir
	@echo "$(BLUE)正在编译 Linux ARM64 (Static Musl)...$(RESET)"
	CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=$(LINKER_LINUX_ARM64) \
	AR=aarch64-linux-musl-ar \
	cargo build --release --target $(TARGET_LINUX_ARM64) -p $(NAME) -p $(CLI_NAME)
	cp target/$(TARGET_LINUX_ARM64)/release/$(NAME) $(DIST_DIR)/$(NAME)-linux-arm64-$(VERSION)
	cp target/$(TARGET_LINUX_ARM64)/release/$(CLI_NAME) $(DIST_DIR)/$(CLI_NAME)-linux-arm64-$(VERSION)
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-linux-arm64-$(VERSION) 和 $(CLI_NAME)-linux-arm64-$(VERSION)$(RESET)"

# Linux 仅服务器端编译
server-linux-amd64: distdir
	@echo "$(BLUE)正在编译 Linux AMD64 仅服务器端 (Static Musl)...$(RESET)"
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=$(LINKER_LINUX_AMD64) \
	AR=x86_64-linux-musl-ar \
	cargo build --release --target $(TARGET_LINUX_AMD64) -p $(NAME)
	cp target/$(TARGET_LINUX_AMD64)/release/$(NAME) $(DIST_DIR)/$(NAME)-linux-amd64-$(VERSION)
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-linux-amd64-$(VERSION)$(RESET)"

server-linux-arm64: distdir
	@echo "$(BLUE)正在编译 Linux ARM64 仅服务器端 (Static Musl)...$(RESET)"
	CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=$(LINKER_LINUX_ARM64) \
	AR=aarch64-linux-musl-ar \
	cargo build --release --target $(TARGET_LINUX_ARM64) -p $(NAME)
	cp target/$(TARGET_LINUX_ARM64)/release/$(NAME) $(DIST_DIR)/$(NAME)-linux-arm64-$(VERSION)
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-linux-arm64-$(VERSION)$(RESET)"

# macOS 编译 (cp 到 dist，ansible 需要实际文件)
macos-x64: distdir
	@echo "$(BLUE)正在编译 macOS x64...$(RESET)"
	cargo build --release --target $(TARGET_MACOS_AMD64) -p $(NAME) -p $(CLI_NAME)
	cp target/$(TARGET_MACOS_AMD64)/release/$(NAME) $(DIST_DIR)/$(NAME)-macos-amd64-$(VERSION)
	cp target/$(TARGET_MACOS_AMD64)/release/$(CLI_NAME) $(DIST_DIR)/$(CLI_NAME)-macos-amd64-$(VERSION)
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-macos-amd64-$(VERSION) 和 $(CLI_NAME)-macos-amd64-$(VERSION)$(RESET)"

# macOS ARM64 仅编译服务器端 (默认目标，直接输出到 target/release)
server-macos-arm64:
	@echo "$(BLUE)正在编译 macOS ARM64 服务器端...$(RESET)"
	cargo build --release -p $(NAME)
	@echo "$(GREEN)完成: target/release/$(NAME)$(RESET)"

# macOS ARM64 编译 (server + cli，cp 到 dist)
macos-arm64: distdir
	@echo "$(BLUE)正在编译 macOS ARM64 (server + cli)...$(RESET)"
	cargo build --release --target $(TARGET_MACOS_ARM64) -p $(NAME) -p $(CLI_NAME)
	cp target/$(TARGET_MACOS_ARM64)/release/$(NAME) $(DIST_DIR)/$(NAME)-macos-arm64-$(VERSION)
	cp target/$(TARGET_MACOS_ARM64)/release/$(CLI_NAME) $(DIST_DIR)/$(CLI_NAME)-macos-arm64-$(VERSION)
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-macos-arm64-$(VERSION) 和 $(CLI_NAME)-macos-arm64-$(VERSION)$(RESET)"

# Windows 编译
windows-x64: distdir
	@echo "$(BLUE)正在编译 Windows x64...$(RESET)"
	CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$(LINKER_WIN64) \
	cargo build --release --target $(TARGET_WIN64) -p $(NAME) -p $(CLI_NAME)
	cp target/$(TARGET_WIN64)/release/$(NAME).exe $(DIST_DIR)/$(NAME)-windows-amd64-$(VERSION).exe
	cp target/$(TARGET_WIN64)/release/$(CLI_NAME).exe $(DIST_DIR)/$(CLI_NAME)-windows-amd64-$(VERSION).exe
	@echo "$(GREEN)完成: $(DIST_DIR)/$(NAME)-windows-amd64-$(VERSION).exe 和 $(CLI_NAME)-windows-amd64-$(VERSION).exe$(RESET)"

# 组合编译
build-linux: linux-amd64 linux-arm64
	@echo "$(GREEN)Linux 版本编译完成$(RESET)"

build-macos: macos-x64 macos-arm64
	@echo "$(GREEN)macOS 版本编译完成$(RESET)"

build-windows: windows-x64
	@echo "$(GREEN)Windows 版本编译完成$(RESET)"

build-all: setup build-linux build-macos build-windows
	@echo "========================"
	@echo "$(GREEN)所有平台版本已编译完成，输出目录: $(DIST_DIR)$(RESET)"
	@ls -lh $(DIST_DIR)

# 发布: 编译 server-linux-amd64 + server-linux-arm64 + macos-arm64 + 创建稳定链接 + Ansible 部署
# 稳定链接不含版本号，供本地 fish function dping 别名使用
dist: server-linux-amd64 server-linux-arm64 macos-arm64
	@echo "$(BLUE)创建稳定链接 (不带版本号，供本地别名使用)...$(RESET)"
	ln -sf $(NAME)-macos-arm64-$(VERSION) $(DIST_DIR)/$(NAME)
	ln -sf $(CLI_NAME)-macos-arm64-$(VERSION) $(DIST_DIR)/$(CLI_NAME)
	@echo "$(GREEN)稳定链接已创建:$(RESET)"
	@echo "$(BLUE)产物清单:$(RESET)"
	@ls -lh $(DIST_DIR)/
	@echo ""
	@echo "$(BLUE)执行 Ansible 部署 (AMD64)...$(RESET)"
	ansible-playbook -i $(ANSIBLE_INVENTORY) $(ANSIBLE_PLAYBOOK) \
		-e dping_version=$(VERSION) \
		-e dping_arch=amd64
	@echo "$(BLUE)执行 Ansible 部署 (ARM64)...$(RESET)"
	ansible-playbook -i $(ANSIBLE_INVENTORY) $(ANSIBLE_PLAYBOOK) \
		-e dping_version=$(VERSION) \
		-e dping_arch=arm64
	@echo "$(GREEN)部署完成$(RESET)"
