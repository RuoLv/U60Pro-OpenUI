# OpenU60（精简版）

把中兴 U60 Pro（MU5250）的触摸屏和网页管理面板做成自己喜欢的界面，并用它做 Wi-Fi 中继/客户端上网。

这个分支保留：

- **触摸屏界面**（`screen/`）：锁屏时钟、网络状态、上网方式、充电、设置。
- **网页管理面板**（`web-admin/`）：概览、信号、移动网络、频段小区、WiFi、路由设置（DNS/DoH、LAN、防火墙、APN、QoS）、SIM 卡、设备管理、工具箱。
- **Wi-Fi 中继**：热点 / Wi-Fi 中继 / 连接 Wi-Fi 三种上网方式，可扫描并连接附近的 Wi-Fi。
- **诊断与运维**：测速、LAN 测速、进程管理、AT 终端、定时任务、在线 OTA 更新。

短信、彩信、VoLTE 电话、APNs 推送、远程访问隧道、Tailscale、Mihomo、广告拦截、eSIM、手机 App 配对已移除。

> 本项目与中兴通讯及任何运营商无关。开启 ADB、修改开机脚本、关闭固件升级都有风险，可能让路由器停在开机画面、失去保修或丢失数据。动手前请先备份。

## 支持的硬件和固件

| 项目 | 说明 |
|---|---|
| 路由器 | 中兴 U60 Pro（MU5250），硬件版本 `MU5250_HW1.0`（高通 SDX75，OpenWrt 23.05） |
| 已验证固件 | 海外版 `STD_PL_MU5250V1.0.0B02` |
| 其他固件 | 国行 B27/B31、港版等**未验证**；先在设备上跑 `scripts/u60/00_preflight.sh` 检查开机同步列表和 Wi-Fi 实现 |
| 电脑 | Windows / macOS / Linux；从源码编译需要 Linux 或 WSL2（macOS 也可） |

## 能做什么

**触摸屏（`openu60-screen`）**

- 锁屏时钟、实时网速、信号、流量、已连接设备、电池。
- 上网方式：SIM 热点 / Wi-Fi 中继 / 连接 Wi-Fi，可直接扫描并选择附近的网络。
- 充电设置：直供电（充电上限）、反向供电。
- 设置：主题、亮度、自动熄屏、唤醒封面、电量百分比、速率单位、时间与时区、USB 模式、回到原厂界面、重启/关机。
- 连按三下电源键在原厂界面和 OpenU60 界面之间切换。

**网页管理面板**

- 地址 `http://192.168.0.1:9090`，用安装时设置的管理密码登录。
- **概览**：信号、实时速率、电池、CPU/内存/温度、流量、客户端、进程 Top。
- **信号监测 / 移动网络 / 频段小区**：信号曲线、数据开关、飞行模式、网络模式、APN、频段/小区锁定、邻区扫描。
- **WiFi**：总开关、2.4G/5G 的 SSID/密码/信道/功率、访客网络。
- **路由设置**：DNS/DoH、LAN/DHCP、防火墙、端口转发、VPN 透传、QoS、域名过滤、APN。
- **SIM 卡**：SIM 信息、IMEI、PIN/PUK、USSD、STK。
- **设备管理**：重启/出厂、省电、快速启动、充电限制、USB 模式。
- **工具箱**：AT 终端、测速、LAN 测速、定时任务、进程管理。

**Wi-Fi 中继**

- 在触摸屏「上网方式」里选择网络；路由器作为客户端连上家里的 Wi-Fi，可以关掉自己的热点（连接 Wi-Fi）或保留热点（Wi-Fi 中继）。
- 守护进程每 30 秒检查一次，掉线会自动恢复；重启后由 `/etc/rc.local` 恢复上次的模式。

## 安装

两条路线，结果一样：

**A. 图形安装器**

- macOS：`desktop/U60Toolkit/`（“U60 刷机助手”，SwiftUI）。
- Windows / macOS / Linux：`desktop/openu60-installer/`（Rust 命令行安装器，带菜单）。

安装器会：开启 ADB → 备份 → 关闭固件自动升级和云服务 → 安装 agent、触摸屏程序和守护脚本 → 写入开机启动。

**B. 命令行脚本**

未验证固件（尤其 B31）先跑只读预检：

```bash
scripts/u60/00_preflight.sh
```

确认守护同步列表和 Wi-Fi 段名/接口后再继续：

```bash
scripts/u60/01_enable_adb.sh                 # 需要路由器后台管理员密码
scripts/u60/02_backup.sh ~/u60/backup-$(date +%Y%m%d)
scripts/u60/03_disable_cloud.sh
# 立刻执行 04，中间不要重启（03 会让主守护进程等待被停用的服务）
scripts/u60/06_build_agent.sh                # 编译 agent + 触摸屏
scripts/u60/04_deploy_agent.sh target/aarch64-unknown-linux-musl/release/zte-agent
```

装好后打开 `http://192.168.0.1:9090`，或直接在路由器屏幕上操作。

详细步骤、备份和救砖见 [docs/openu60/install.md](docs/openu60/install.md)。

## 在线升级（OTA）

`zte-agent` 的更新地址在编译时确定，默认是本 fork：

```
https://github.com/RuoLv/openu60/releases/download/router-update
```

判断逻辑（`zte-agent/src/update.rs`）：

1. 同时请求默认地址和 `OPENU60_UPDATE_MIRRORS` 里的镜像，取 `manifest.json`；
2. 用内置的 Ed25519 公钥验证 `manifest.json.sig`，只接受签名正确的清单；
3. 比较清单里的 `build` 和本机编译时的 `OPENU60_BUILD`，更大才更新；
4. 只写入固定的五个文件（agent、屏幕程序、三个脚本），每个文件先校验 SHA-256；
5. 新文件放进 staging，旧文件备份到 previous，然后退出让守护进程拉起新 agent；
6. 新 agent 60 秒内没有确认自己正常，看门狗在两分钟后自动恢复旧文件。

只有编译时 `OPENU60_CHANNEL=public` 或 `relay` 的构建会自更新；普通 `cargo build` 的 channel 是 `dev`，永远不会自动更新。

发布自己的版本：

```bash
# 私钥只在你的机器上；不要提交
export SIGNING_KEY=~/u60/update-signing-key.pem
BUILD=3 VERSION=0.3.1 PUBLISH=1 scripts/u60/release.sh
```

脚本会编译 public 通道的 agent 和屏幕程序、生成并签名 `manifest.json`，然后用 `gh` 上传到本仓库的 `router-update` release。内置公钥对应的私钥保存在 `~/u60/update-signing-key.pem`，请备份；丢失后旧设备无法再验证新清单。

## 从源码构建

需要 Rust stable、`aarch64-unknown-linux-musl` target，以及一个 musl 交叉链接器。推荐 `cargo-zigbuild`：

```bash
rustup target add aarch64-unknown-linux-musl
cargo install cargo-zigbuild
cargo zigbuild --release --target aarch64-unknown-linux-musl -p zte-agent -p openu60-screen
```

WSL2 / Linux 上也可以用 `aarch64-linux-musl-gcc` 或 Zig 的 `cc` 作为链接器（见 `.cargo/config.toml`）。

网页管理面板：

```bash
cd web-admin && pnpm install && pnpm build   # 输出到 zte-agent/web-dist/index.html
```

不构建前端也能编译，agent 会嵌入一个占位页。

测试：

```bash
cargo test -p zte-agent -p openu60-screen
```

触摸屏页面可以在电脑上渲染成 PNG 预览（不占真机）：

```bash
cargo run -p openu60-screen --bin screen-preview -- <sans.ttf> <digits.ttf> out/
```

## 目录结构

| 目录 | 内容 |
|---|---|
| `zte-agent/` | 路由器 agent：HTTP API（:9090）、Wi-Fi、充电、USB、时钟、屏幕守护 |
| `screen/` | 触摸屏程序（DRM KMS，320×480） |
| `web-admin/` | 网页管理面板（React + Vite，编译时嵌入 agent） |
| `scripts/u60/` | 安装、备份、编译、部署脚本；`device/` 是装到路由器上的脚本 |
| `desktop/U60Toolkit/` | macOS 图形安装器 |
| `desktop/openu60-installer/` | Windows/macOS/Linux 命令行安装器 |
| `docs/` | 安装、运行时、架构和研究记录 |

## 重要风险

- `/etc/config/zte_topsw_daemon.conf` 里列出的守护进程**不能**用 `init.d disable` 停用，否则开机会卡在 logo。要停用就注释掉配置里的对应行。
- 根文件系统只读，改动落在 `/zteoverlay`；`/data` 可写。`init.d disable` 会留下 whiteout，重启后仍然生效。
- 目前没有可靠的整机写回流程；完整备份主要用于留档。
- 关闭固件升级、中兴云和 TR-069 可能违反厂商服务条款；开启 ADB 可能失去保修。

## 许可证

MIT，见 [LICENSE](LICENSE)，保留上游项目的原始版权声明。`scripts/u60/01_enable_adb.sh` 移植自 amenekowo/mu5250_tweaking，按 GPL-3.0 发布。