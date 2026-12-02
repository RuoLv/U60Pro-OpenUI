# 架构

这个分支做触摸屏、网页管理面板、Wi-Fi 中继，以及网页面板里的诊断/运维功能（测速、LAN 测速、进程管理、AT 终端、定时任务、SIM/频段/路由设置、OTA）。安装见 [install.md](install.md)，运行细节见 [router-runtime.md](router-runtime.md)。

## 总览

```
                    ┌──────────────────── 路由器（SDX75 / OpenWrt 23.05）────────────────────┐
                    │                                                                      │
  触摸屏 ────────────┤ openu60-screen（DRM/KMS，320×480）                                    │
                    │        │ HTTP :9090（本机 token）                                     │
                    │        ▼                                                             │
  浏览器 ─── HTTP ────┤ zte-agent（Rust，/data/zte-agent，tiny_http :9090）                    │
  :9090             │        ├─ 状态：CPU / 内存 / 电池 / 温度 / 信号 / 流量                  │
                    │        ├─ Wi-Fi：热点、访客网络、中继/客户端（ubus/uci/iw）           │
                    │        ├─ 充电：直供电、充电上限、反向供电                             │
                    │        ├─ USB 模式与时钟                                              │
                    │        ├─ SIM / 频段 / 路由 / 防火墙 / DNS-DoH                          │
                    │        ├─ 测速 / LAN 测速 / 进程 / AT / 定时任务                        │
                    │        ├─ OTA：清单签名验证、暂存、回滚                                 │
                    │        └─ 屏幕守护：openu60-screen watch                              │
                    │                     │                                                │
                    │                     └─ ubus / uci / iw / sysfs / /proc               │
                    │                                                                      │
                    │ Wi-Fi 上行脚本：/data/local/tmp/wifi_uplink.sh                         │
                    │ 守护：/data/local/tmp/zte-agent-run.sh（崩溃/卡死自动重启）              │
                    └──────────────────────────────────────────────────────────────────────┘
```

## 组件

| 部分 | 代码 | 说明 |
|---|---|---|
| agent | `zte-agent/src/` | HTTP API、状态采集、Wi-Fi、充电、USB、时钟、屏幕守护 |
| 触摸屏 | `screen/src/` | `main.rs` 事件循环、`pages/` 各页面、`display.rs` DRM、`input.rs` 触摸/电源键 |
| 网页面板 | `web-admin/` | React 单页应用，构建产物嵌入 agent 二进制 |
| 路由器脚本 | `scripts/u60/device/` | `zte-agent-run.sh`、`wifi_uplink.sh`、`wifi_uplink_dhcp.sh` |
| 安装工具 | `desktop/` | macOS SwiftUI 版和跨平台 Rust 版 |

## agent 模块

```
main.rs            启动：事件总线、充电守护、时钟、屏幕守护、Wi-Fi 守护、HTTP
server.rs          tiny_http :9090；非 /api 路径返回嵌入的网页面板
handlers.rs        AppState（auth、cpu、cache、charge_limit）和登录/状态接口
auth.rs            Bearer token；密码来自 ZTE_AGENT_PASSWORD；本机 token 写在 /tmp
cache.rs           ubus 读结果按 key 合并缓存（单飞 + TTL + 事件失效）
event_bus.rs       只启动一个 `ubus listen`，把事件分发给订阅者
wifi.rs            热点/访客网络设置（uci + reload）
wifi_wan.rs        中继/客户端模式、扫描、连接、掉线自动恢复
device_ext.rs      温度、充电器、充电上限
usb.rs             USB 模式、反向供电
clock.rs           时间与时区
screen_watch.rs    保持 openu60-screen watch 运行
screen_api.rs      读取屏幕设置里的 enabled
system.rs          /proc、sysfs、速度采样、进程列表、线程创建、zte_post_wifi.sh 卡死清理
ubus.rs            ubus / uci 调用
at_cmd.rs          AT 口（/dev/at_mdm0）
at_terminal.rs     AT 终端
sim.rs             SIM 信息、PIN/PUK
cell.rs            频段/小区锁定、邻区扫描、信号检测
router.rs          DNS、LAN、防火墙、端口转发、VPN、QoS、APN
doh/               DNS over HTTPS 代理
network_ext.rs     WAN/LAN/客户端/速率
modem_ext.rs       数据开关、飞行模式、网络模式、运营商扫描
speedtest.rs       测速
lan_test.rs        LAN ping/上传/下载
scheduler.rs       定时任务
update.rs          OTA 清单签名验证、下载、暂存、回滚
telephony.rs       USSD（通话相关代码已删除）
stk/               SIM Toolkit
```

## HTTP API

除了 `POST /api/auth/login`，所有接口都要 `Authorization: Bearer <token>`。

| 分组 | 接口 |
|---|---|
| 认证 | `POST /api/auth/login` |
| 状态 | `GET /api/battery`、`/api/cpu`、`/api/memory`、`/api/network/signal`、`/api/data-usage`、`/api/device/thermal`、`/api/device/charger` |
| 充电 | `GET/PUT /api/device/charge-control` |
| Wi-Fi | `GET /api/wifi/status`、`PUT /api/wifi/settings`、`GET/PUT /api/wifi/guest` |
| Wi-Fi 上行 | `GET /api/wifi/wan/status`、`POST /api/wifi/wan/scan`、`GET /api/wifi/wan/scan`、`POST /api/wifi/wan/connect`、`POST /api/wifi/wan/disconnect`、`PUT /api/wifi/wan/mode` |
| USB | `GET /api/usb/status`、`PUT /api/usb/mode`、`PUT /api/usb/powerbank` |
| 时间 | `GET/PUT /api/system/time`、`GET /api/system/timezones` |
| 更新 | `GET /api/update/status`、`POST /api/update/check`、`POST /api/update/apply` |
| 移动网络 | `/api/network/*`、`/api/modem/*` |
| SIM / 频段 | `/api/sim/*`、`/api/cell/*`、`/api/ussd/*`、`/api/stk/*` |
| 路由/防火墙/DoH | `/api/router/*`、`/api/doh/*` |
| 运维 | `/api/speedtest/*`、`/api/lan/*`、`/api/system/top`、`/api/system/kill-bloat`、`/api/at/*`、`/api/scheduler/*` |

返回统一为 `{"ok": true, "data": ...}` 或 `{"ok": false, "error": "..."}`。

## 触摸屏

- `screen` 是独立进程。`openu60-screen watch` 等待电源键连按三下后启动 `run`；`run` 自己持有 `/tmp/openu60-screen-run.lock`，同一时间只允许一个实例。
- 画面用 `tiny-skia` 绘制到 DRM dumb buffer，双缓冲原子翻页；**不能用 legacy SETCRTC**（这块硬件会重启）。
- 数据来自 agent 的 loopback 接口（`/tmp/openu60-local.token`）。网速和时钟走独立 1 秒线程，不随 agent 轮询变慢。
- 页面：封面、网络、上网方式、充电、设置。设置里可改主题、亮度、自动熄屏、唤醒封面、电量百分比、速率单位、时间、USB 模式。
- `screen-preview` 用假数据把页面渲染成 PNG，方便在电脑上改版式。

## OTA

`update.rs` 从固定地址读取 `manifest.json` + `manifest.json.sig`，用内置 Ed25519 公钥验签，比较 `build` 后按 SHA-256 校验每个文件；staging/previous 加看门狗回滚。默认地址是本 fork 的 `router-update` release，只有 `OPENU60_CHANNEL=public|relay` 的构建才启用。发布流程见根目录 README 的“在线升级（OTA）”。

## Wi-Fi 中继

三种模式：

| 模式 | 含义 |
|---|---|
| `hotspot` | 用 SIM 卡上网，开自己的热点 |
| `repeater` | 连家里的 Wi-Fi 上网，同时继续开热点 |
| `client` | 连家里的 Wi-Fi 上网，关闭自己的热点 |

`wifi_wan.rs` 调 `wifi_uplink.sh` 完成扫描、连接和模式切换，脚本把状态写到 `/data/local/tmp/wifi_mode.conf`（含 SSID 和密码，0600）。触摸屏切换模式时读取这个文件，复用上次的网络。

`wifi-uplink-guard` 每 30 秒检查一次：处于中继/客户端模式而上行断开，连续两次就执行 `wifi_uplink.sh restore`；卡住超过 5 分钟的 join/scan 会被杀掉重来。开机 45 秒后 `/etc/rc.local` 也会恢复上次的模式。

## 路由器上的数据文件

| 路径 | 内容 |
|---|---|
| `/data/zte-agent` | agent 二进制 |
| `/data/local/tmp/start_zte_agent.sh` | 启动脚本，内含管理密码（0700） |
| `/data/local/tmp/zte-agent-run.sh` | 守护进程 |
| `/data/local/tmp/wifi_uplink.sh`、`wifi_uplink_dhcp.sh`、`wifi_mode.conf` | Wi-Fi 上行脚本和保存的模式 |
| `/data/openu60/screen/` | 触摸屏程序、设置、壁纸；放一个 `disabled` 文件可停用它 |
| `/tmp/zte-agent.log`、`/tmp/zte-agent.prev.log` | agent 日志（内存里，重启清空） |
| `/tmp/openu60-local.token` | 屏幕程序访问本机 API 的 token |