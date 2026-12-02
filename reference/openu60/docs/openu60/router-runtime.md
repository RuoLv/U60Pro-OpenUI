# 路由器运行时

这篇讲 agent 在路由器上怎么启动、怎么保活、有哪些后台守护、重启后哪些东西会自己恢复，以及 Wi-Fi 上行的细节。

## 文件系统

- 根文件系统 `/` 是只读的 ext4；`/etc` 是可写 overlay（落在 `zteoverlay` 分区），改动重启后保留；`/data` 可写；`/tmp` 在内存里，重启就清空。
- agent 和脚本放在 `/data`，开机钩子写在 `/etc/rc.local`。完整文件清单见 [architecture.md](architecture.md#路由器上的数据文件)。

## 启动链

```
/etc/rc.local
 ├─ sh /data/local/tmp/start_zte_agent.sh                           导出管理密码
 │    └─ start-stop-daemon -S -b -x /data/local/tmp/zte-agent-run.sh 守护进程（新会话）
 │         └─ /data/zte-agent >> /tmp/zte-agent.log
 └─ (sleep 45; sh /data/local/tmp/wifi_uplink.sh restore) &          恢复 Wi-Fi 上行
```

为什么用 `start-stop-daemon -b`：adbd 在 adb 会话结束时会杀掉整个进程组，而这台机器的 busybox 没有 `setsid`。`start-stop-daemon` 会在可执行文件“已经在运行”时拒绝启动，所以要用专门的包装脚本，不能直接写 `/bin/sh`。

## 守护进程（`zte-agent-run.sh`）

源码在 `scripts/u60/device/zte-agent-run.sh`。

- agent 不管因为什么退出（崩溃、panic、被 OOM 杀掉），都会在 **3 秒**后重启。启动后不到一分钟就退出、而且连续 5 次时，改成每 60 秒重试一次，免得坏掉的二进制把 CPU 跑满。
- 看门狗：启动 2 分钟后开始，每 60 秒请求一次 agent 的 HTTP 端口，**连续 3 次**（约 3 分钟）完全没有响应就判定卡死，杀掉重启。
- 日志：`/tmp/zte-agent.log` 超过 2 MB 时裁剪到最后 512 KB；每次重启前把上一轮的末尾存到 `/tmp/zte-agent.prev.log`。
- 启动前清理父进程已经是 1 的 `ubus listen`：已退出的 agent 留下的这些子进程会继续占着 :9090，导致新 agent 绑定失败、悄无声息地退出。只清理孤儿进程，不碰厂商自己的监听进程。
- 存在 `/tmp/zte-agent.stop` 时守护进程会退出。

**正确的停止和重启方式**：光执行 `killall zte-agent` 没用，守护进程会用旧的环境变量把它重新拉起来。要先让守护进程退出：

```bash
adb shell 'touch /tmp/zte-agent.stop
for d in /proc/[0-9]*; do
  [ "$(tr "\0" "\n" < $d/cmdline 2>/dev/null | sed -n 2p)" = /data/local/tmp/zte-agent-run.sh ] && kill ${d#/proc/}
done
killall zte-agent'
adb shell 'rm -f /tmp/zte-agent.stop; sh /data/local/tmp/start_zte_agent.sh'
```

**环境变量**（写在 `start_zte_agent.sh` 里）：

| 变量 | 默认值 | 作用 |
|---|---|---|
| `ZTE_AGENT_PASSWORD` | 无 | 管理密码；不设则不鉴权，**不要这样用** |
| `ZTE_AGENT_BIND` | `0.0.0.0:9090` | HTTP 监听地址 |
| `ZTE_AGENT_THREADS` | 4 | HTTP 工作线程数 |

## 后台守护

| 守护 | 节奏 | 做什么 |
|---|---|---|
| 守护进程看门狗 | 60 秒，连续 3 次 | HTTP 无响应就重启 agent |
| `charge-limit` | 事件驱动 + 回退轮询 | 按充电上限停止/恢复充电，见 `charge_policy.rs` |
| `wifi-uplink-guard` | 启动 150 秒后，每 30 秒 | 中继/客户端模式下上行断了就执行 `wifi_uplink.sh restore`；卡住超过 5 分钟的 join/scan 会被杀掉重来 |
| 屏幕守护（`screen_watch.rs`） | 启动 30 秒后 | 保持 `openu60-screen watch` 运行，退出后自动重启 |
| Wi-Fi 脚本清理 | 启动 150 秒后每 5 分钟；每次从休眠唤醒后 150 秒再查一次 | 杀掉卡死的 `/sbin/zte_post_wifi.sh`（固件缺陷） |
| 定时任务 `scheduler` | 开机宽限期后 | 执行网页面板里配置的定时任务 |
| OTA `update-check` | `public`/`relay` 构建；启动 5 分钟后，每 12 小时 | 拉取并验证更新清单 |
| OTA `update-confirm` | 升级后的新 agent 运行 60 秒 | 确认升级成功；未确认时看门狗两分钟后回滚 |

## 在线升级

编译时 `OPENU60_CHANNEL=public`（或 `relay`）和 `OPENU60_BUILD=<递增数字>` 的构建才会自动检查更新；`dev` 构建不会。默认清单地址是 `https://github.com/RuoLv/openu60/releases/download/router-update`，可用编译期 `OPENU60_UPDATE_BASE` 或运行时镜像列表覆盖。清单必须用内置公钥对应的私钥签名，流程见根目录 README 的“在线升级（OTA）”。

## 关闭的厂商服务

`03_disable_cloud.sh`（或安装器）会停用 `zte_dm`、`zte_topsw_fota_result`（固件升级）、`zte_smart_manage`、`zte_topsw_get_brand`、`scp_agent`（中兴云），关闭 TR-069 周期上报，并停用 `zte_cutoff_protect`。安装时还会关闭中兴固件自带的**每周定时重启**：

```bash
uci set zwrt_zte_mc.reboot_schedule.reboot_schedule_enable=0; uci commit zwrt_zte_mc
```

## 重启后的恢复

- `/etc/rc.local` 启动 agent 和守护进程，45 秒后恢复上次的 Wi-Fi 上行模式。
- `wifi_mode.conf` 里保存 SSID/PSK；中继/客户端模式下，守护进程会自动重连。
- 充电上限保存在 `/data/openu60/charge_limit.json`，agent 启动后继续执行。
- 屏幕设置和壁纸在 `/data/openu60/screen/`，位置不变就保留。

## Wi-Fi 上行

脚本是 `scripts/u60/device/wifi_uplink.sh`：

```bash
sh /data/local/tmp/wifi_uplink.sh mode hotspot
sh /data/local/tmp/wifi_uplink.sh mode repeater <SSID> [BSSID]
sh /data/local/tmp/wifi_uplink.sh mode client <SSID> [BSSID]
sh /data/local/tmp/wifi_uplink.sh scan
sh /data/local/tmp/wifi_uplink.sh status
sh /data/local/tmp/wifi_uplink.sh restore
```

- `repeater`：一个频段接上游，另一个频段继续开热点。
- `client`：接上游，关闭自己的热点。
- 密码从 `/data/local/tmp/wifi_mode.conf` 读取（0600，写入时用 `umask 077`）。
- 触摸屏「上网方式」页和 agent 的 `/api/wifi/wan/*` 都操作这套脚本。

## Wi-Fi 7

固件默认可能没有打开 Wi-Fi 7。网页和触摸屏只使用固件已经暴露的开关；改 `uci` 前先确认固件版本支持，错误的 `htmode` 会让 Wi-Fi 起不来。恢复方法：

```bash
uci show wireless | grep htmode
uci set wireless.<radio>.htmode='HE80'   # 或固件原本的值
uci commit wireless; wifi reload
```

## 日志

```bash
adb shell 'tail -100 /tmp/zte-agent.log'
adb shell 'tail -100 /tmp/zte-agent.prev.log'
```

## 不要做的事

- 不要用 `init.d disable` 停用 `/etc/config/zte_topsw_daemon.conf` 里列出的服务（会卡 boot logo）；注释配置里的行。
- 不要在触摸屏程序运行时直接 `kill -9` 厂商的 `zte_topsw_devui`；用屏幕里的「回到原厂界面」或连按三下电源键。
- 不要用 legacy DRM `SETCRTC`；这块硬件会重启。
- 不要在 `wifi_uplink.sh` 之外直接改 `wireless` 配置后不 `wifi reload`。