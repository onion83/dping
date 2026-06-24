# 项目名称
NAME = rust-speedtest
# 编译输出目录
DIST_DIR = dist

# 目标平台
TARGET_WIN64 = x86_64-pc-windows-gnu
TARGET_MACOS_ARM64 = aarch64-apple-darwin
TARGET_LINUX64 = x86_64-unknown-linux-musl
TARGET_LINUX_ARM64 = aarch64-unknown-linux-musl

# 链接器配置 (macOS 交叉编译所需)
LINKER_WIN64 = x86_64-w64-mingw32-gcc
LINKER_LINUX64 = x86_64-linux-musl-gcc
LINKER_LINUX_ARM64 = aarch64-linux-musl-gcc

# 颜色定义
BLUE = \033[1;34m
GREEN = \033[1;32m
RESET = \033[0m

.PHONY: all help clean setup set-version build-all windows-x64 macos-arm64 linux-x64 linux-arm64

all: help

# 编译前自动更新 Cargo.toml 版本为当前日期 (YYYY.mm.dd)
set-version:
	@VER=$$(date "+%Y.%-m.%-d") && \
	awk -v ver="$$VER" '/^version = / && !done {sub(/version = "[^"]*"/, "version = \"" ver "\""); done=1} {print}' Cargo.toml > Cargo.toml.tmp && \
	mv Cargo.toml.tmp Cargo.toml && \
	echo "版本已更新为: $$VER"

help:
	@echo "$(BLUE)Rust Speedtest 编译脚本$(RESET)"
	@echo "========================"
	@echo "可用命令:"
	@echo "  $(GREEN)make setup$(RESET)          - 安装所需的 Rust target"
	@echo "  $(GREEN)make set-version$(RESET)    - 更新版本号为当前时间"
	@echo "  $(GREEN)make build-all$(RESET)     - 编译所有平台版本 (自动更新版本号)"
	@echo "  $(GREEN)make windows-x64$(RESET)   - 仅编译 Windows x64 版本"
	@echo "  $(GREEN)make macos-arm64$(RESET)   - 仅编译 macOS ARM64 版本"
	@echo "  $(GREEN)make linux-x64$(RESET)     - 仅编译 Linux x64 (musl) 版本"
	@echo "  $(GREEN)make linux-arm64$(RESET)   - 仅编译 Linux ARM64 (musl) 版本"
	@echo "  $(GREEN)make clean$(RESET)         - 清理编译产物"

setup:
	@echo "$(BLUE)正在安装目标平台支持...$(RESET)"
	rustup target add $(TARGET_WIN64) $(TARGET_MACOS_ARM64) $(TARGET_LINUX64) $(TARGET_LINUX_ARM64)

clean:
	@echo "$(BLUE)正在清理...$(RESET)"
	cargo clean
	rm -rf $(DIST_DIR)

build-all: set-version setup macos-arm64 linux-x64 
	@echo "========================"
	@echo "$(GREEN)所有平台版本已编译完成，输出目录: $(DIST_DIR)$(RESET)"
	@ls -lh $(DIST_DIR)

$(DIST_DIR):
	mkdir -p $(DIST_DIR)

windows-x64: $(DIST_DIR)
	@echo "$(BLUE)正在编译 Windows x64...$(RESET)"
	CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$(LINKER_WIN64) \
	cargo build --release --target $(TARGET_WIN64)
	cp target/$(TARGET_WIN64)/release/$(NAME).exe $(DIST_DIR)/$(NAME)-windows-x64.exe

macos-arm64: $(DIST_DIR)
	@echo "$(BLUE)正在编译 macOS ARM64...$(RESET)"
	cargo build --release --target $(TARGET_MACOS_ARM64)
	cp target/$(TARGET_MACOS_ARM64)/release/$(NAME) $(DIST_DIR)/$(NAME)-macos-arm64

linux-x64: $(DIST_DIR)
	@echo "$(BLUE)正在编译 Linux x64 (Static Musl)...$(RESET)"
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=$(LINKER_LINUX64) \
	AR=x86_64-linux-musl-ar \
	cargo build --release --target $(TARGET_LINUX64)
	cp target/$(TARGET_LINUX64)/release/$(NAME) $(DIST_DIR)/$(NAME)-linux-x64

linux-arm64: $(DIST_DIR)
	@echo "$(BLUE)正在编译 Linux ARM64 (Static Musl)...$(RESET)"
	CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=$(LINKER_LINUX_ARM64) \
	AR=aarch64-linux-musl-ar \
	cargo build --release --target $(TARGET_LINUX_ARM64)
	cp target/$(TARGET_LINUX_ARM64)/release/$(NAME) $(DIST_DIR)/$(NAME)-linux-arm64
