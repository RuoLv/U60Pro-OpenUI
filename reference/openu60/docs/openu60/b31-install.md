# B31 安装顺序（OpenU60 slim fork）

适用：`CN_ZTE_MU5250V1.0.0B31`，已通过 `zunlock.py` 解锁，ADB root 可用。

**不要运行 `scripts/u60/01_enable_adb.sh`**：B31 删除了 `zwrt_bsp.usb.set`，这个脚本必然失败。解锁由 `zunlock.py` 完成。

## 0. 只在当前 Git Bash 窗口设置一次 PATH

```bash
export PATH="/c/Users/SXHZ-1120/u60-tools/bin:/c/Users/SXHZ-1120/AppData/Local/Microsoft/WinGet/Packages/Google.PlatformTools_Microsoft.Winget.Source_8wekyb3d8bbwe/platform-tools:/c/Users/SXHZ-1120/AppData/Local/Microsoft/WinGet/Packages/jqlang.jq_Microsoft.Winget.Source_8wekyb3d8bbwe:$PATH"
cd /c/Users/SXHZ-1120/openu60
```

## 1. 确认 ADB root

```bash
adb devices
adb shell 'id; uci get zwrt_common_info.common_config.integrate_version'
```

期望：设备列表里有 `device`，`id` 输出 `uid=0(root)`，固件是 `CN_ZTE_MU5250V1.0.0B31`。

## 2. 备份（安装前）

已有快照：

```
C:\Users\SXHZ-1120\u60-backups\b31-stock-20261202-171120\
```

包含 `uci-export-all.txt`、`rc.local`、`zteoverlay.tar`、`partitions-mounts.txt`、`zte-recovery/`。

需要重做时：

```bash
D=~/u60-backups/b31-stock-$(date +%Y%m%d-%H%M%S)
mkdir -p "$D"
adb shell 'uci export' > "$D/uci-export-all.txt"
adb shell 'cat /etc/rc.local' > "$D/rc.local"
adb shell 'cat /proc/partitions; echo ---; mount; echo ---; df -h' > "$D/partitions-mounts.txt"
adb shell 'tar -C /zteoverlay -cf - . 2>/dev/null' > "$D/zteoverlay.tar"
cp -a ~/.local/share/open-u60-pro/recovery "$D/zte-recovery"
```

整块 eMMC（约 7.75 GB，约 40 分钟，纯读取；**不是一键还原手段**）：

```bash
adb exec-out 'dd if=/dev/mmcblk0 bs=4M 2>/dev/null' > "$D/mmcblk0.img"
adb exec-out 'dd if=/dev/mmcblk0boot0 bs=4M 2>/dev/null' > "$D/mmcblk0boot0.img"
adb exec-out 'dd if=/dev/mmcblk0boot1 bs=4M 2>/dev/null' > "$D/mmcblk0boot1.img"
sha256sum "$D"/mmcblk0*.img > "$D/SHA256SUMS"
```

## 3. 预检

```bash
scripts/u60/00_preflight.sh
```

必须确认：

- 同步列表里的 `zte_dm`、`zte_topsw_fota_result`、`zte_smart_manage` 会由 03/04 在停止前注释。
- Wi-Fi 有 `wifi0/wifi1`、`main_2g/main_5g`、`guest_2g/guest_5g`，接口 `wlan0/wlan2`，`phy0` 支持 `managed`。
- `zwrt_wlan report` 有输出。
- `/data` 至少 100 MB 空闲。

B31 实测：以上均满足；`wlan0/wlan2` 都在 `phy0` 上，`wifi_uplink.sh` 会在同一 phy 上新建 `wlan4` 做 station。

## 4. 编译（已有产物可跳过）

```bash
scripts/u60/06_build_agent.sh
```

产物：

```
target/aarch64-unknown-linux-musl/release/zte-agent
target/aarch64-unknown-linux-musl/release/openu60-screen
```

当前已编译好；`04_deploy_agent.sh` 会从同一目录把屏幕程序一起推上去。

## 5. 安装（03 和 04 之间不要重启）

```bash
scripts/u60/03_disable_cloud.sh
scripts/u60/04_deploy_agent.sh target/aarch64-unknown-linux-musl/release/zte-agent
```

03 会：

- 先把同步列表里要停的服务注释掉，再停止/禁用它们。
- 关闭 FOTA、中兴云、TR-069 周期上报、`zte_cutoff_protect`。

04 会：

- 停止 supervisor 和旧 agent，清理残留 `ubus listen`。
- 推送 `zte-agent` 和 `openu60-screen`。
- 推送 `zte-agent-run.sh`、`wifi_uplink.sh`、`wifi_uplink_dhcp.sh`。
- 写 `/data/local/tmp/start_zte_agent.sh` 和 `/etc/rc.local` 钩子。
- 关闭固件每周定时重启。
- 启动并验证 `:9090`。

## 6. 重启

```bash
adb reboot
```

等 60–90 秒，然后：

```bash
adb devices
adb shell 'ubus call zwrt_topsw_daemon.sync get_sync_info "{}"'
adb shell 'pidof zte-agent; pidof openu60-screen'
```

- `get_sync_info` 应为 `"noSyncModuleName": "sync success"`。
- `zte-agent` 应在运行；`openu60-screen` 通常启动后 30 秒左右出现。

## 7. 功能验证

网页：

```bash
curl -s http://192.168.0.1:9090/api/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"password":"你的管理密码"}'
```

拿到 token 后：

```bash
curl -s http://192.168.0.1:9090/api/wifi/status -H "Authorization: Bearer $TOKEN" | head -c 500
curl -s http://192.168.0.1:9090/api/sms/capacity -H "Authorization: Bearer $TOKEN"
```

触摸屏：

- 连按三下电源键切换 OpenU60 / 原厂界面。
- 上网方式页扫描并连接一个 Wi-Fi，确认中继/客户端模式生效。
- 短信页能看到 B31 上的短信。

## 8. 安装后快照（建议）

```bash
D2=~/u60-backups/b31-installed-$(date +%Y%m%d-%H%M%S)
mkdir -p "$D2"
adb shell 'tar -C /data -cf - zte-agent openu60 local 2>/dev/null' > "$D2/data.tar"
adb shell 'cat /etc/rc.local' > "$D2/rc.local"
adb shell 'uci export' > "$D2/uci-export-all.txt"
```

## 9. 回退

### 9.1 只回退我们的安装（最常用）

```bash
adb shell 'touch /tmp/zte-agent.stop; killall zte-agent 2>/dev/null'
adb shell 'rm -f /data/zte-agent; rm -rf /data/openu60'
adb shell 'rm -f /data/local/tmp/start_zte_agent.sh /data/local/tmp/zte-agent-run.sh /data/local/tmp/wifi_uplink.sh /data/local/tmp/wifi_uplink_dhcp.sh'
adb shell 'cp /data/zte_topsw_daemon.conf.orig /etc/config/zte_topsw_daemon.conf'
adb push "$D/rc.local" /tmp/rc.local && adb shell 'cp /tmp/rc.local /etc/rc.local; chmod 755 /etc/rc.local'
adb shell 'for s in zte_dm zte_topsw_fota_result zte_smart_manage; do /etc/init.d/$s enable; done'
adb reboot
```

（`$D` 是第 2 步的备份目录。）

### 9.2 回到原厂配置

用 B31 网页后台的“配置恢复”，上传：

```
.../b31-stock-.../zte-recovery/2dec4d42-.../back_parameter.orig
```

这是 ZTE 自己的加密配置备份，恢复后 ADB 开机行也会消失。

### 9.3 整机镜像

`mmcblk0.img` 只用于留档。**没有可靠的一键写回流程**；不要在正常启动的系统里直接 `dd` 回去。设备不能启动时，需要 ZTE 恢复环境/UART/EDL，属于另一套流程。

## 10. 红线

- 不要用 `init.d disable` 停用同步列表里的服务；必须注释 `zte_topsw_daemon.conf`。
- 03 和 04 之间不要重启。
- 不要用 `abctl --set_active` 切 A/B 槽。
- 不要把备份后缀、IMEI、管理密码提交到仓库或公开。