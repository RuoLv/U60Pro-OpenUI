# B31：进入 ADB 模式与恢复原状

本文记录在 **U60 Pro（MU5250，固件 `BD_CNMU5250V1.0.0B31`）** 上重新打开 ADB 的完整过程，
以及在测试结束后恢复 stock（无 ADB）状态的方法。全部操作都在 macOS 主机上验证过，
最后验证时间 **2026-12-02**。

> 前置阅读：[SAFETY.md](SAFETY.md)、[B31-UNLOCK-STATUS.md](B31-UNLOCK-STATUS.md)、
> [OPERATIONS.md](OPERATIONS.md) §3。
> 备份后缀、IMEI、后台密码不要写进仓库。

## 0. 先判断设备当前在哪个状态

```bash
# 主机侧：USB 组合
ioreg -p IOUSB -l -w 0 | grep -E '"idProduct"|"USB Product Name"'
```

| `idProduct` | 含义 |
|---|---|
| `0x1403`（5123） | stock 组合（RNDIS），**没有 ADB** |
| `0x1404`（5124） | 解锁组合，包含 `ffs.adb` |
| `0x1405`（5125） | 另一种 factory/USB 组合；本次解锁前就是这个值，此时**也没有** ADB |

```bash
# 主机侧：ADB
adb devices -l          # 期望：<serial>  device
```

设备侧核对（有 ADB 时）：

```bash
adb shell 'echo usb_op=$(cat /sys/class/android_usb/android0/usb_op)'
adb shell 'echo state=$(cat /sys/class/android_usb/android0/state)'
adb shell 'for f in /sys/kernel/config/usb_gadget/g1/configs/c.1/f*; do echo "$f -> $(readlink $f)"; done'
adb shell 'grep -n usb_op /etc/rc.local'
```

期望：

- `usb_op=1`（或 `2`）
- `state=CONFIGURED`
- functions 里出现 `.../functions/ffs.adb`
- `/etc/rc.local` 有一行 `echo 1 > /sys/class/android_usb/android0/usb_op`

## 1. 为什么网页开关不可用

`zwrt_bsp.usb.set {"mode":"debug"}` 在 **B28 就被移除**，B31 上直接返回 `[3]`。
所以任何“网页打开调试”的教程在 B31 上都无效。可用的只有
**配置备份/恢复路径**（`scripts/zunlock.py`）。

另外注意：`zwrt_bsp.usb list` 报告的 `mode` 是**运行时**值，可能和
`/etc/config/zwrt_bsp_usb` 里的配置不一致。本次解锁前就是运行时 `user`、
配置 `factory`——这正说明有服务在启动后期覆盖了模式。

## 2. 进入 ADB 模式

### 2.1 准备

```bash
brew install android-platform-tools    # adb
python3 -c 'import cryptography'       # 可选；没有则走 openssl CLI
```

需要两样东西：

- **路由器后台管理员密码**（网页登录那个）
- **备份后缀**（`ZTE_BACKUP_SUFFIX`，不在仓库里，需另行保存）

主机必须连着路由器的网络（Wi-Fi 或 USB 网卡），能访问 `http://192.168.0.1/`。

### 2.2 只读演练（不改设备）

```bash
cd /path/to/U60Pro-OpenUI
ROUTER_PW='<后台密码>' ZTE_BACKUP_SUFFIX='<后缀>' \
  python3 scripts/zunlock.py --gw 192.168.0.1 --dry-run --keep-work /tmp/zunlock
```

判定：

- 走到 `[+] patched package ready` 且没有报错 → 后缀正确、通道可用
- 报 `decryption failed — wrong suffix` → 后缀不对，停下来重新找后缀

> **本次实测的一个坑**：如果设备当前 `rc.local` 里**已经有**那行 payload，
> `zunlock.py` 会以 `rc.local already contains the payload — nothing to do` 退出
> （退出码非 0）。这**不是**错误——它表示以前解锁过。但这同时说明：
> “payload 在” 不等于 “ADB 在”。见 §4。

### 2.3 正式解锁（会重启，约 90 秒断网）

```bash
ROUTER_PW='<后台密码>' ZTE_BACKUP_SUFFIX='<后缀>' \
  python3 scripts/zunlock.py --gw 192.168.0.1 --yes --keep-work /tmp/zunlock
```

脚本会：登录 → 生成并下载备份 → 解密 → 在 `etc/rc.local` 的 shebang 后插入
`echo 1 > /sys/class/android_usb/android0/usb_op` → 重打包 → 上传（校验 sha256）
→ 触发 `device_restore_proc`。设备恢复配置并重启。

原始加密备份会保留在：

```
~/.local/share/open-u60-pro/recovery/<uuid>/back_parameter.orig
```

**这个目录要留着**，它是回退的底线。

### 2.4 等设备回来

```bash
for i in $(seq 1 40); do
  curl -s -m 3 -o /dev/null -w '%{http_code}' http://192.168.0.1/ | grep -q 200 && break
  sleep 3
done
adb kill-server; adb devices -l
```

看到 `0x1404` 且 `adb devices` 有 `device` 即成功。

## 3. 恢复 stock（关闭 ADB）

目标：让设备回到出厂 USB 组合（`PID_1403`，只有 RNDIS），并且**下次启动也不再出现 ADB**。

### 3.1 有 ADB 时（推荐）

```bash
# 1) 去掉 rc.local 里的解锁行（只删 payload 行，保留原厂 flash-protect 块）
adb shell 'sed -i "/^echo 1 > \/sys\/class\/android_usb\/android0\/usb_op$/d" /etc/rc.local'
adb shell 'sh -n /etc/rc.local && echo SYNTAX_OK'
adb shell 'grep -n usb_op /etc/rc.local'     # 应只剩 flash-protect 里的读取行

# 2) 确认 UCI 里 USB 模式回到 user（factory = 调试组合）
adb shell 'uci get zwrt_bsp_usb.mode.mode'
adb shell 'uci set zwrt_bsp_usb.mode.mode=user; uci commit zwrt_bsp_usb'
```

然后重启：

```bash
adb reboot
```

> **不要**在运行时写 `/sys/class/android_usb/android0/usb_op`（SAFETY 红线 7）。
> 运行时写 `0`/`2` 会让 gadget 死掉，直到下次重启。恢复只能靠 **rc.local + 重启**。

### 3.2 没有 ADB 时（锁在 stock，但 rc.local 里还留着 payload）

正常情况下 stock 就是目标状态，**什么都不用做**。
只有当你确认 `rc.local` 里仍有 payload、而你想彻底清掉时，才需要走备份/恢复：
用 `zunlock.py` 的同一套机制生成一个“去掉 payload”的包（当前脚本没有内置
`--remove`，需要手工改包，参考 `/tmp/reinject.py` 的做法，逻辑反过来即可）。

### 3.3 恢复出厂式重置

不推荐：会清掉 `/data` 上的 agent、备份和 SSH 密钥。只有设备被改乱时才考虑。

## 4. 本次遇到并确认的失败模式

### 4.1 “payload 在但 ADB 不在”

**现象**：`/etc/rc.local` 有 `echo 1 > .../usb_op`，但主机枚举是 `PID_1403`，
`zwrt_bsp.usb list` 返回 `{"mode":"user"}`，而备份里的
`/etc/config/zwrt_bsp_usb` 是 `option mode 'factory'`。

**原因**：B31 启动后期会把 USB 模式从 `factory` 覆盖回 `user`，`usb_op=1`
只解除 BSP 的 flash-protect，**不决定 gadget 组合**。adbd 没有起来，
`ffs.adb` 功能就不会挂到 `configs/c.1` 上。

**本次生效的修复**：在 payload 里**追加一条延迟回写**，让 USB 服务初始化完之后
再把 UCI 模式设回 `factory`：

```sh
echo 1 > /sys/class/android_usb/android0/usb_op
(sleep 25; uci set zwrt_bsp_usb.mode.mode=factory; uci commit zwrt_bsp_usb) &
```

注入脚本见 `/tmp/reinject.py`（复用 `zunlock` 的加解密与打包；只替换 rc.local
里的 payload 段，保留原厂 flash-protect 块，并断言它仍在）。

重启后实测：

```
usb_op=1
state=CONFIGURED
f6 -> ../../../../usb_gadget/g1/functions/ffs.adb
idProduct = 0x1404
adb devices -> 0123456789ABCDEF  device
```

### 4.2 拔插 USB 不能替代重启

`usb_op` 在 rc.local 里是**开机时**读的；重新插线只会让 gadget 重新枚举，
不会重新执行 rc.local。测试过：拔插后仍是 `0x1405`，重启后才变 `0x1404`。

### 4.3 `--harden` 会删掉 payload

`scripts/deploy-components.py --harden` 按设计会**移除** USB 调试行，
所以部署完第一次重启后 ADB 就没了（[B31-UNLOCK-STATUS.md](B31-UNLOCK-STATUS.md)）。
**SSH :2222 才是持久通道**。如果设备上 SSH 也没了，就回到 §2 重新解锁。

## 5. 解锁后的只读接口测试

（见 [OPENU60-PROGRESS.md](OPENU60-PROGRESS.md) 的“在 B31 上只读测试”一节；
`OPENU60_READONLY_TEST=1` 只启动 HTTP API，不做任何写操作。）

## 6. 红线清单

- 不要 `init.d disable` `zte_topsw_daemon.conf` 里的守护进程（会卡 logo）
- 不要运行时写 `usb_op`；只能改 rc.local + 重启
- 不要碰分区（`dd` / `mtd` / `fw_setenv` / `abctl --set_active`）
- 备份后缀、IMEI、后台密码不提交
- 上传包前必须核对 sha256（`zunlock.py` 已自动做）

## 7. 构建与部署（B31 实测）

本机（macOS arm64）需要：

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
source "$HOME/.cargo/env"
rustup default stable
rustup target add aarch64-unknown-linux-musl
brew install zig
cargo install cargo-zigbuild
```

仓库的 `.cargo/config.toml` 默认指定 `aarch64-linux-musl-gcc`，本机没有这个
链接器，所以构建时要用：

```bash
cargo zigbuild --locked --release -p zte-agent --target aarch64-unknown-linux-musl
```

产物：`target/aarch64-unknown-linux-musl/release/zte-agent`。

> 注意：`rustup default stable` 之后如果 `cargo --version` 报
> `could not choose a version of cargo`，先 `rustup default stable` 再重开 shell
>（本次遇到过一次，重新执行即恢复）。

## 8. 网络通道的注意事项

解锁/恢复使用网页 ubus（`http://192.168.0.1/ubus/`），要求主机有到
`192.168.0.0/24` 的路由。实测中会遇到两种情况：

- 主机连路由器 **Wi-Fi**：`192.168.0.1` 可直连，`zunlock.py` / `zusbpayload.py` 可用。
- 主机只连 **USB**、且 `rndis0` 为 `NO-CARRIER`：网页不可达，但 **ADB 可用**。

有 ADB 时，后续的文件部署、服务启停、状态检查全部走 ADB，不需要网页通道：

```bash
adb push <file> /data/local/tmp/
adb shell '...'
adb forward tcp:19090 tcp:19090   # 需要本机访问设备端口时
```

设备侧网络状态（ADB 可读）：

```bash
adb shell 'ip -4 addr show | grep inet'
adb shell 'ip route'
```

## 9. 切换到自定义屏幕（openu60-screen）

### 9.1 三种运行方式

| 方式 | 命令 | 行为 |
|---|---|---|
| 直接接管 | `openu60-screen run` | 停掉 stock UI，立刻显示我们的界面；退出时自动恢复 stock UI |
| 后台等待 | `openu60-screen watch` | 显示保持 stock UI；三连按电源键（或手机 App 请求）才切换 |
| 部署脚本 | `./deploy-screen-openu60.sh` | 构建 + 安装到 `/data/openu60/screen/` + 启动 `watch` |

### 9.2 手动安装并接管

```bash
cd screen-openu60
cargo zigbuild --release --target aarch64-unknown-linux-musl

adb push target/aarch64-unknown-linux-musl/release/openu60-screen /data/openu60/screen/openu60-screen
adb shell 'chmod 755 /data/openu60/screen/openu60-screen'
adb shell '/data/openu60/screen/openu60-screen run'
```

`run` 的前置条件（缺少任一项会打印原因并**自动恢复 stock UI**）：

- `/usr/ui/fonts/ZTEZhengYuan.ttf` 和 `/usr/ui/fonts/Oswald-Regular.ttf`
- `/dev/dri/card0`
- `/etc/init.d/zte_topsw_devui`
- `/sys/class/leds/led:lcd/brightness`

实测启动日志：

```
[screen] fonts loaded in 118 ms
[screen] first frame ready at 214 ms
[screen] screen is ours at 3187 ms
```

### 9.3 回到 stock UI

```bash
# 前台/后台运行都一样：发 SIGTERM，程序会自己把 stock UI 拉回来
adb shell 'killall openu60-screen'
```

实测退出日志与结果：

```
[screen] leaving (stock)
```
`zte_topsw_devui` 随后自动重启。

如果程序被 `kill -9` 或崩溃（来不及恢复），手动拉起 stock UI：

```bash
adb shell '/etc/init.d/zte_topsw_devui start'
```

> `zte_topsw_devui` 在 `zte_topsw_daemon.conf` 的同步列表里，**只能 stop/start，绝不能
> `disable`**（会卡 logo）。`run` 模式内部就是 stop → SIGKILL → 退出时 start。

### 9.4 开机启动与触发方式

**推荐**：开机只启动 `watch`，需要时再切到我们的界面。`watch` 自带保护：

- 开机后 60 秒内不响应（`uptime < 60`），避免和固件启动屏障抢屏幕；
- 连续崩溃两次会在 120 秒内拒绝再次接管；
- `/data/openu60/screen/disabled` 存在时忽略所有触发。

```sh
# rc.local 的 exit 0 之前
sh -c '/data/openu60/screen/openu60-screen watch >/tmp/openu60-screen.log 2>&1' &
```

打开界面的三种方式：

| 方式 | 操作 |
|---|---|
| 三连按电源键 | 每次间隔 < 600 ms、每次 < 800 ms |
| 手机 App 请求 | 创建 `/tmp/openu60-screen-open` 文件（agent 会代做） |
| 直接接管 | `openu60-screen run` |

`watch` 在屏幕程序退出后会自己 `start_stock()`，所以每次切回 stock 都会自动完成。

临时禁用（不删文件）：

```bash
adb shell 'touch /data/openu60/screen/disabled'
```

> 注意：`--harden` 或 FOTA 可能清掉 rc.local，重启后需要重新检查。
> 更稳妥的做法是等我们自己的 agent 安装脚本，由 `agent/src/openu60_screen_watch.rs` 守护。

### 9.5 屏幕依赖的接口

屏幕只访问 `http://127.0.0.1:9090`（见 `screen-openu60/src/data.rs` 的 `BASE`），
19 个路径全部由 agent 提供。本次实测全部可用，其中 `/api/sms/list`、`/api/sms/read`、
`/api/usb/mode`、`/api/usb/powerbank` 只接受 POST/PUT。
