# 安装

两条路线，结果一样：用图形安装器点几下，或者按顺序跑 `scripts/u60/` 里的脚本。两条路线都要先在路由器上开启 ADB，都会关闭中兴的固件升级和每周定时重启，再装上 agent、触摸屏程序和开机钩子。

> **先读这里**
> - 目前只在海外版固件 `STD_PL_MU5250V1.0.0B02` 上验证过。别的固件（国行 B27/B31 等）上，厂商守护进程列表和 Wi-Fi 实现可能不同，请先自行确认。
> - 改动可能让路由器停在开机 logo、失去保修或丢数据。先做备份，备份里有设备标识和配置，不要公开。
> - **路由器后台管理员密码**只在开启 ADB 时用一次；**管理密码**是安装 agent 时生成的，网页和 API 用它登录。

## 0. 在未验证固件（B31、B27 等）上先跑预检

```bash
scripts/u60/00_preflight.sh
```

它只读，不改路由器。需要 ADB 已开启，或已有 SSH（`ssh -p 2222 root@192.168.0.1`）。

重点看两段：

**守护同步列表** `/etc/config/zte_topsw_daemon.conf`

安装器会停用 `zte_dm`、`zte_topsw_fota_result`、`zte_smart_manage`、`zte_topsw_get_brand`、`scp_agent`、`zte_cutoff_protect`。只要其中任何一个还在同步列表里，**停止它之后重启就会卡 logo**。本仓库的 03/04 和两个安装器已经改成：在停止之前先把同步列表里对应的行注释掉，所以 B31 多列几个服务也不会卡。

预检会打印每个服务是否在同步列表、以及文件原文。如果某个服务在列表里但安装器不会停它，没问题，保持原样即可。**03 和 04 之间不要重启。**

**Wi-Fi 实现**

agent 假定这些名字存在：

| 项 | 期望 |
|---|---|
| UCI 段 | `wifi0`、`wifi1`（2.4G/5G 射频），`main_2g`、`main_5g`（主 SSID），`guest_2g`、`guest_5g`（访客） |
| 接口 | `wlan0`（2.4G AP）、`wlan2`（5G AP），并能在某个 phy 上新建 `wlan4`（managed/station） |
| ubus | `zwrt_wlan` 的 `reload`、`report`、`wlan_get_guest_access_left_time` |
| 工具 | `iw`、`wpa_supplicant`、`udhcpc`、`ubus`、`uci` |
| 旧配置 | `zte_mbb.wifi.*`（部分字段回退读取） |

预检会逐项打印。如果段名/接口名不同，网页的 Wi-Fi 页和 `wifi_uplink.sh` 不能直接复用，需要按 B31 的实际名字改；如果 `zwrt_wlan report` 不存在或字段不同，网页 Wi-Fi 页会缺数据，但触屏的「上网方式」仍可能工作（它主要走 `wifi_uplink.sh`）。

**ADB**

`01_enable_adb.sh` 走的是网页登录后调用 `zwrt_bsp.usb set {"mode":"debug"}`。据社区反馈 B31 封堵了这条路；如果 01 失败，不要强行绕过，先用现有的 SSH 或 U-Boot/串口手段确认，再决定是否继续。

## 1. 准备

**硬件**：U60 Pro、能传数据的 USB-C 线、一台电脑。开启 ADB 时，电脑要连着 U60 的 Wi-Fi（访问 `http://192.168.0.1`），同时用 USB 线连着路由器（ADB 走 USB）。

**软件**：

```bash
# macOS
brew install android-platform-tools jq zig pnpm node
# Ubuntu / WSL2
sudo apt-get install -y android-tools-adb jq
# Rust（所有平台）
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustup target add aarch64-unknown-linux-musl
cargo install cargo-zigbuild
```

构建网页面板需要 pnpm。构建 macOS 图形安装器需要 Xcode（macOS 15 及以上）。

## 2. 路线 A：图形安装器

**macOS**：`desktop/U60Toolkit/`（“U60 刷机助手”）

```bash
(cd web-admin && pnpm install && pnpm build)
scripts/u60/06_build_agent.sh
desktop/U60Toolkit/sync_payload.sh
cd desktop/U60Toolkit && xcodegen generate
xcodebuild -project U60Toolkit.xcodeproj -scheme U60Toolkit -configuration Release \
  -derivedDataPath build build
open "build/Build/Products/Release/U60 刷机助手.app"
```

**Windows / macOS / Linux**：`desktop/openu60-installer/`

```bash
cd desktop/openu60-installer
cargo build --release
./target/release/openu60-installer
```

菜单里按顺序做：开启 USB 调试 → 备份 → 安装 → 查看状态。也可以直接用子命令：

```bash
openu60-installer enable-adb
openu60-installer backup ~/u60/backup
openu60-installer install
openu60-installer status
openu60-installer uninstall
```

安装器会生成一个 8–64 位的管理密码（字母、数字和 `-_.`），**只显示这一次**。更新时可以选择保留现有密码。

## 3. 路线 B：命令行脚本

所有脚本都在仓库根目录下运行。

### 01 开启 ADB

```bash
scripts/u60/01_enable_adb.sh
```

先读取固件信息和登录盐值，交互输入后台管理员密码（不回显，不写盘），再调用 `zwrt_bsp.usb set {"mode":"debug"}` 给 USB 加上 ADB。路由器不在 `192.168.0.1` 时：`GATEWAY=192.168.x.1 scripts/u60/01_enable_adb.sh`。

### 02 备份

```bash
scripts/u60/02_backup.sh "${U60_HOME:-$HOME/u60}/backup-$(date +%Y%m%d)"
```

保存设备信息、分区表、挂载信息、关键 UCI 配置和全部 `uci export`，再用 `dd` 经 `adb exec-out` 导出 `mmcblk0`（约 7.6 GB）和两个 boot 区，并比对 md5。系统运行时整盘 md5 对不上属正常，两个 boot 区应当一致。目前没有公开可靠的整机写回流程，完整备份主要用于留档。

### 03 关闭固件升级和中兴云

```bash
scripts/u60/03_disable_cloud.sh
```

停用 `zte_dm`（每天检查固件升级）、`zte_topsw_fota_result`、`zte_smart_manage`、`zte_topsw_get_brand`、`scp_agent`，关闭 TR-069 周期上报，停用 `zte_cutoff_protect`。

> **警告：03 之后要马上执行 04，中间不要重启。** `zte_dm` 和 `zte_topsw_fota_result` 在 `/etc/config/zte_topsw_daemon.conf` 的开机同步列表里；用 init.d 停用了列表里的进程，开机会一直卡在 logo。04 的第一步就是把这两行注释掉。

### 06 编译

```bash
scripts/u60/06_build_agent.sh
```

输出 `target/aarch64-unknown-linux-musl/release/zte-agent` 和 `openu60-screen`。没有 `cargo-zigbuild` 时，可以用 `aarch64-linux-musl-gcc` 或 Zig 的 `cc` 作为链接器。

### 04 部署

```bash
scripts/u60/04_deploy_agent.sh target/aarch64-unknown-linux-musl/release/zte-agent
```

会停止旧的守护进程和 agent，推送二进制和脚本，写启动脚本和 `/etc/rc.local` 开机钩子，关闭固件的每周定时重启，然后启动并验证 `:9090`。

## 4. 装好之后

1. 连上路由器的 Wi-Fi。
2. 浏览器打开 `http://192.168.0.1:9090`，用管理密码登录。面板只有 Wi-Fi 设置。
3. 路由器触摸屏：连按三下电源键切换界面；「上网方式」里选择 SIM 热点 / Wi-Fi 中继 / 连接 Wi-Fi；「设置」里改外观、亮度、时间等。
4. 要卸载：`desktop/U60Toolkit/Resources/payload/u60.sh uninstall`，或 `openu60-installer uninstall`。

## 5. 从电脑调用 API

```bash
TOKEN=$(curl -s http://192.168.0.1:9090/api/auth/login \
  -H 'Content-Type: application/json' -d '{"password":"你的管理密码"}' \
  | sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
curl -s http://192.168.0.1:9090/api/wifi/status -H "Authorization: Bearer $TOKEN" | head -c 500
```

接口列表见 [architecture.md](architecture.md#http-api)。

## 6. 卸载与还原

- 卸载会停止 agent 和屏幕程序、去掉 `/etc/rc.local` 钩子，把 Wi-Fi 切回热点模式。`/data/openu60` 里的数据保留。
- 固件升级仍保持关闭；需要时执行 `/etc/init.d/zte_dm enable` 和 `/etc/init.d/zte_topsw_fota_result enable`，并把 `zte_topsw_daemon.conf` 里注释掉的两行恢复。
- 卸载后如果屏幕还显示 OpenU60 界面，执行 `sh /data/local/tmp/start_zte_agent.sh` 前先删掉 `/data/openu60/screen/openu60-screen`，或连按三下电源键切回原厂界面。

## 7. 脚本一览

| 脚本 | 作用 |
|---|---|
| `01_enable_adb.sh` | 开启 USB 调试 |
| `02_backup.sh` | 配置/整盘备份 |
| `03_disable_cloud.sh` | 关闭固件升级、中兴云、TR-069 |
| `04_deploy_agent.sh` | 部署 agent + 屏幕 + 开机钩子 |
| `06_build_agent.sh` | 交叉编译 agent 和屏幕程序 |
| `device/zte-agent-run.sh` | 路由器上的守护进程 |
| `device/wifi_uplink.sh` | Wi-Fi 中继/客户端切换与恢复 |