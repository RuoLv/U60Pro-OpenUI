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

## 2026-12-02 实测记录

| 项 | 结果 |
|---|---|
| 备份后缀 | 解密成功（后缀见本地 `.env.local`，不入库）|
| 设备固件 | `BD_CNMU5250V1.0.0B31` / `CN_ZTE_MU5250V1.0.0B31` |
| `zwrt_bsp.usb.set` | 返回 `[3]`，B31 已删除该 RPC |
| 解锁前状态 | `PID_1403`，`zwrt_bsp.usb` 报告 `mode=user`，但备份配置写的是 `factory` |
| 解锁方式 | `zusbpayload.py` 注入 `usb_op=1` + 延迟回写 `mode=factory` |
| 解锁后 | `PID_1404`、`usb_op=1`、`state=CONFIGURED`、`f6 -> ffs.adb`、ADB 串号 `0123456789ABCDEF` |
| `/data` 状态 | 干净（27.4M / 1.8G），无历史 agent / dropbear |
| 主机网络 | 仅 `192.168.31.53`；`rndis0` 为 NO-CARRIER，网页 `192.168.0.1` 不可达，ADB 可用 |

### 只读接口测试结果（2026-12-02，真机 B31）

agent 以 `OPENU60_READONLY_TEST=1` 在 `127.0.0.1:19090` 启动，经 `adb forward` 测试。

| 接口 | 结果 |
|---|---|
| `/api/dashboard`、`/api/battery`、`/api/cpu`、`/api/memory` | 200，数据与 `zwrt_mc.device.manager` 一致 |
| `/api/network/signal` | 200，SA n41、RSRP -97、运营商 CMCC |
| `/api/wifi/status` | 200，2.4G/5G SSID、EHT160、信道、加密方式均正确 |
| `/api/wifi/wan/status` | 200，`mode=hotspot` |
| `/api/sms/capacity`、`POST /api/sms/list` | 200，26 条短信，UCS2 中文解码正常 |
| `/api/device/thermal` | 200，14 路温度传感器全部可读 |
| `/api/data-usage` | 200，日/月/账期流量 |
| `/api/system/time`、`/api/system/timezones` | 200 |
| `/api/sim/info`、`/api/at/port` | 200，AT 端口 `/dev/at_mdm0` |
| `/api/router/firewall`、`/api/doh/status` | 200 |
| `PUT /api/usb/mode` | 200，`adb=true, changed=false`（当前已是 debug） |
| `GET /api/usb/status` | 200，`composition_functions` 含 `ffs.adb` |
| `/api/network/speed`、`/api/network/clients`、`/api/device/charger`、`/api/device/charge-control` | 200 |

备注：

- `/api/sms/list`、`/api/usb/mode`、`/api/usb/powerbank` 只接受 POST/PUT，用 GET 测会得到 404，属预期。
- 设备时区配置为 `UTC`，所以 `/api/system/time` 的 `offset_label` 是 `UTC+00:00`；这是设备配置，不是 agent 问题。
- `/api/wifi/status` 会返回明文 Wi-Fi 密码（与原厂行为一致），仅绑定 LAN 时使用。

完整操作步骤见 [B31-ADB-RECOVERY.md](B31-ADB-RECOVERY.md)。

## 已知限制

1. **Wi-Fi client 模式**：OpenUI 的 uplink 始终保留热点，所以我们的“连接 Wi-Fi（关闭热点）”目前表现为 repeater。热点和 repeater 正常。
2. **USB 模式**：B31 删除了 `zwrt_bsp.usb.set`。兼容层只报告当前 RNDIS/ADB 状态；`charging` 返回 501。ADB 由 `rc.local` 的 `usb_op` 控制，不在运行时写。
3. ~~**设备尚未端到端测试**~~：2026-12-02 已在 B31 真机完成只读接口测试。
4. ~~**ADB 当前不在**~~：2026-12-02 已恢复，见 [B31-ADB-RECOVERY.md](B31-ADB-RECOVERY.md)。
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

- [x] 恢复 B31 的 ADB，跑上面的只读接口测试（2026-12-02 完成）
- [x] 修正只读测试中发现的响应结构差异（本轮未发现差异）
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
## 2026-12-02 第二轮：屏幕数据、键盘、文案

### 修复：屏幕只显示样式、没有数据

**症状**：运行 `openu60-screen run` 后界面渲染正常，但所有数值为空。

**根因**：屏幕从 `/tmp/openu60-local.token` 读取本机 API token
（`screen-openu60/src/data.rs` 的 `TOKEN_FILE`），而 OpenUI agent 从来不写这个文件。
参考实现 `reference/openu60/zte-agent/src/auth.rs` 里 agent 启动时生成随机 token
并写入该文件，校验时额外接受它、**但只限 loopback**。OpenUI agent 缺了这一环，
屏幕每个请求都拿不到 `Authorization`，于是静默失败。

**修复**（三处）：

| 文件 | 改动 |
|---|---|
| `agent/src/auth.rs` | 加 `local_token` 字段、`random_hex()`、`publish_local_token()`、`is_local_token()`，文件模式 0600 |
| `agent/src/main.rs` | 启动时调用 `publish_local_token()` |
| `agent/src/server.rs` | 鉴权时接受本地 token，条件是 `client_ip.is_loopback()` |

**真机验证**：

| 场景 | 结果 |
|---|---|
| loopback + 本地 token | 200 |
| LAN 地址 + 本地 token | 401 |
| loopback + 错误 token | 401 |

安全边界：token 文件泄漏也不能从 LAN 打开 API。

### 新增：屏幕内 Wi-Fi 密码键盘

**问题**：中继模式连接新加密网络时，屏幕提示“请在手机 SIM 随行 app 里输入密码”，
用户必须用手机操作，不合理。

**实现**：

- 新增 `screen-openu60/src/pages/keyboard.rs`：320×480 屏内键盘，4 行字母+数字，
  底栏为 ⇧ / 空格 / ⌫ / 取消 / 连接。`Layout::new()` 同时供绘制和点击命中使用，
  两者不会漂移。
- 新增 `Action::RelayAskPassword(ssid)`：未知加密网络点击后打开键盘。
- `App::keyboard: Option<Keyboard>`，键盘打开时吞掉所有触摸。
- 连接成功后 toast 提示；失败提示“连接失败，请检查密码”。

### 变更：去掉“SIM 随行”文案

`screen-openu60` 中 4 处已全部清除：

| 位置 | 原 | 新 |
|---|---|---|
| `actions.rs` 中继未知网络 | 请在手机 SIM 随行 app 里连接 | `需要密码`（实际由 `RelayAskPassword` 处理）|
| `main.rs` 启动页标题 | SIM 随行 | U60 Pro |
| `main.rs` 底部连接提示 | 正在连接 SIM 随行… | 正在连接… |
| `pages/wifi.rs` 列表右侧 | 手机输密码 | 输入密码 |
| `pages/wifi.rs` 底部说明 | 新的加密网络请在手机 SIM 随行 app 里输入密码 | 点网络名可直接在本屏输入密码 |

`reference/openu60/` 是上游快照，未改动。

### 变更：亮灭屏改为瞬时

去掉 `run()` 主循环里 sleep / wake 的 260–300 ms 淡入淡出和背光渐变，改为直接
`set_backlight(0)` / `present + set_backlight(brightness)`。启动动画从 900 ms 缩短到 500 ms。
退出时的 220 ms 淡出保留（那是切回原厂界面的过渡，不是亮灭屏）。

### 已知问题（未修）

`/api/stk/menu` 持续返回 `busy: true`、`status: initializing`、`reason: Requesting the
SIM Toolkit menu`，`command_id` 每次相同。原因是 modem 没有应答 STK 菜单请求
（测试卡为中国电信，可能不支持 STK）。不影响其他功能，但 STK 页面会一直为空。
如果要在 B31 上支持 STK，需要给 `agent/src/stk/` 的初始化加超时与失败态。

### 待验证

- [ ] 键盘实际点击：需要人在屏幕前操作（构建产物在
      `screen-openu60/target/aarch64-unknown-linux-musl/release/openu60-screen`）
- [ ] 键盘输入密码后能真正连上中继网络
- [ ] 大写下划、删除、取消的实际行为

## 教训

1. **“界面有样式没数据”先看鉴权，不要先怀疑解析。** 屏幕的取数路径是
   `token 文件 → Api::get → 解析`，其中任何一步返回 `None` 都会静默跳过更新。
   两个程序对接时，先确认共享的凭证/文件确实存在。
2. **`pgrep -f <名字>` 会匹配到自己的 shell**，因为启动它的命令行里也含这个名字。
   在设备上用 `pgrep | xargs kill` 前先把模式锚定（`^/tmp/xxx$`），否则容易误杀或
   空跑。
3. **`cargo test` 在 macOS 上跑不了这个 agent**：`agent/src` 里大量 Linux 专属的
   `libc` 符号（`SOCK_CLOEXEC`、`SO_BINDTODEVICE`、`__errno_location`）没有 `cfg` 隔离，
   在 Linux 主机上测试才有效。交叉编译 `cargo zigbuild` 是本地最快的正确性检查。
4. **brew 装 zig 会拉 llvm（约 200 MB）**，而且并发跑两次 `brew install` 会互相锁死，
   报 “A brew install process has already locked”。一次只跑一个。
5. **Cargo 在 IPv6 半开连接上会长时间卡在 “Blocking”，看起来像死机。**
   设置 `CARGO_HTTP_MULTIPLEXING=false` 后恢复；`cargo fetch` 的进度输出也会被
   `| tail` 缓冲，误以为没在下载。
