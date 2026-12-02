# OpenU60 UI 移植进度（B31）

最后更新：2026-12-02  
分支：`openu60-ui`（推送到 `git@github.com:RuoLv/U60Pro-OpenUI.git`）  
最近提交：

```
3a1e5b8 agent: add read-only test mode for compatibility checks
affe56e agent: finish OpenU60 module compatibility; stop tracking screen build artifacts
b4f0cc3 agent: OpenU60 UI compatibility routes
7f35144 Add OpenU60 web panel and touchscreen UI source
```

## 目标

保留 OpenU60 的网页管理面板和 Rust 触摸屏，后端使用 **OpenUI agent**（原生支持 B31），而不是继续维护 openu60 的自研 agent。

## 已完成

| 组件 | 状态 |
|---|---|
| `web-admin-openu60/` | 我们的 React 面板，单文件构建 `dist/index.html`（约 439 KB），API 指向 `http://<路由器>:9090` |
| `screen-openu60/` | 我们的 Rust DRM/KMS 触摸屏，aarch64 构建约 1.9 MB |
| `agent` | 加入兼容模块后 aarch64 构建约 3.5 MB |
| 原始 `web-app/`、C 版 `screen/` | 未改动；C 版屏幕在检测到我们屏幕后会让位 |
| `reference/openu60/` | 当前 openu60 仓库源码快照（不含 `.git`、`target`、`node_modules`），供换电脑后参考 |

### 兼容模块

| 文件 | 内容 |
|---|---|
| `agent/src/openu60_compat.rs` | 状态、短信、Wi-Fi guest/uplink、USB mode、时钟 |
| `agent/src/openu60_routes.rs` | 频段小区、路由/防火墙、移动网络、设备扩展、测速/LAN/定时任务、SIM/USSD/STK、DoH、短信转发 |
| `agent/src/openu60_clock.rs` | 时间与时区 |
| `agent/src/openu60_cell.rs` | 频段/小区锁定、邻区扫描、STC、信号检测 |
| `agent/src/openu60_router.rs` | DNS/LAN/防火墙/QoS/VPN/域名过滤/APN |
| `agent/src/openu60_modem.rs` | 数据开关、飞行模式、网络模式、运营商扫描/注册 |
| `agent/src/openu60_sim.rs` | SIM 信息、PIN/PUK、解锁 |
| `agent/src/openu60_telephony.rs` + `agent/src/stk/` | USSD、STK |
| `agent/src/openu60_speedtest.rs` | 测速 |
| `agent/src/openu60_lan.rs` | LAN ping/上传/下载 |
| `agent/src/openu60_scheduler.rs` | 定时任务 |
| `agent/src/openu60_sms_forward.rs` | 短信转发 |
| `agent/src/doh/` | DoH 代理 |
| `agent/src/openu60_screen_watch.rs` | 守护我们的 Rust 屏幕 |

### 路由覆盖

已核对：`web-admin-openu60` 和 `screen-openu60` 里所有具体的 `/api/...` 路径，都有 reference 原生路由或上述 compat 路由。唯一没有字面路由的是 `/api/` 本身（仅作基路径）。

### 部署脚本

| 脚本 | 作用 |
|---|---|
| `deploy-dashboard-openu60.sh` | 构建面板并交给 `deploy-components.py --dashboard` |
| `deploy-screen-openu60.sh` | 构建/安装 Rust 屏幕，停止并改名 `/data/bin/openui-screen` |
| `OPENU60_READONLY_TEST=1` | 只启动 HTTP API，不启动屏幕/上行/调度/短信转发/DoH/TTL/WireGuard/Clash/USB/LAN 修改 |

## 已知限制

1. **Wi-Fi client 模式**：OpenUI 的 uplink 始终保留热点，所以我们的“连接 Wi-Fi（关闭热点）”目前表现为 repeater。热点和 repeater 正常。
2. **USB 模式**：B31 删除了 `zwrt_bsp.usb.set`。兼容层只报告当前 RNDIS/ADB 状态；`charging` 返回 501。ADB 由 `rc.local` 的 `usb_op` 控制，不在运行时写。
3. **设备尚未端到端测试**：代码已构建，但还没在 B31 上启动我们的兼容 agent 验证接口。
4. **ADB 当前不在**：设备现在枚举为 `VID_19D2 PID_1403`（stock RNDIS），Windows 上没有 ADB 接口。测试前需要先恢复 ADB。
5. **agent 部署**：目前还需使用 OpenUI 的 `setup.sh` / `deploy-components.py`，或者手工推送；还没有我们自己的 agent 安装脚本。

## 在 B31 上只读测试（不修改设备）

前置：ADB 可用（`adb devices` 有设备）。

```bash
# 1. 推送到 /tmp（不覆盖设备上的任何已有文件）
adb push target/aarch64-unknown-linux-musl/release/zte-agent /tmp/openu60-agent-test
adb shell 'chmod 755 /tmp/openu60-agent-test'

# 2. 只读模式启动到 19090
adb shell '(trap "" HUP; ZTE_AGENT_PASSWORD=test ZTE_AGENT_BIND=127.0.0.1:19090 OPENU60_READONLY_TEST=1 /tmp/openu60-agent-test >/tmp/openu60-agent-test.log 2>&1 &)'
adb forward tcp:19090 tcp:19090
```

登录并读取（**不要调用写接口**）：

```bash
TOKEN=$(curl -s http://127.0.0.1:19090/api/auth/login \
  -H 'Content-Type: application/json' -d '{"password":"test"}' \
  | sed -n 's/.*"token":"\([^"]*\)".*/\1/p')

for p in /api/dashboard /api/network/signal /api/battery /api/wifi/status \
         /api/wifi/wan/status /api/sms/capacity /api/device/thermal \
         /api/data-usage /api/system/time /api/sim/info /api/router/firewall \
         /api/doh/status; do
  printf '%-28s ' "$p"
  curl -s -o /dev/null -w '%{http_code}\n' "http://127.0.0.1:19090$p" -H "Authorization: Bearer $TOKEN"
done
```

测完清理：

```bash
adb forward --remove tcp:19090
adb shell 'killall openu60-agent-test 2>/dev/null; rm -f /tmp/openu60-agent-test /tmp/openu60-agent-test.log'
```

## 换电脑后的环境

```bash
git clone git@github.com:RuoLv/U60Pro-OpenUI.git
cd U60Pro-OpenUI
git checkout openu60-ui
```

需要：

- Rust stable + `aarch64-unknown-linux-musl` target
- musl 交叉链接器（`cargo-zigbuild` 或 `aarch64-linux-musl-gcc`）
- Node 20/22 + pnpm（构建面板）
- Android platform-tools（测试 B31）
- 可选：B31 解锁用的 `ZTE_BACKUP_SUFFIX`（不在仓库里，需另行保管）

构建：

```bash
# agent
cargo build --release --target aarch64-unknown-linux-musl -p zte-agent

# screen
cd screen-openu60
cargo build --release --target aarch64-unknown-linux-musl

# web
cd web-admin-openu60
pnpm install --frozen-lockfile
pnpm build
```

## 下一步

- [ ] 恢复 B31 的 ADB，跑上面的只读接口测试
- [ ] 修正只读测试中发现的响应结构差异
- [ ] 端到端安装：agent + 面板 + 屏幕，验证短信收发、Wi-Fi 中继、触摸屏
- [ ] 实现 Wi-Fi client 模式（关闭热点）
- [ ] 提供我们自己的 agent 安装脚本（基于 OpenUI 的 transaction 或直接 adb）
- [ ] 在真机验证 Cells / Router / Tools 页面

## 安全红线

- B31 的同步列表服务不能用 `init.d disable`；要改 `/etc/config/zte_topsw_daemon.conf`。
- 不要运行时写 `/sys/class/android_usb/android0/usb_op`；改 `rc.local` 并重启。
- 不要在设备上直接 `dd` 回整机镜像；没有可靠的一键写回流程。
- 备份后缀、IMEI、管理密码不要提交到仓库。
- `reference/openu60/` 是源码快照，不是构建产物；不要把 `target` / `node_modules` 加进来。