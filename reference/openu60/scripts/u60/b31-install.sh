#!/usr/bin/env bash
# B31 OpenU60 install helper for Windows Git Bash.
#
#   ./scripts/u60/b31-install.sh check      # read-only: ADB root, firmware, sync list, Wi-Fi
#   ./scripts/u60/b31-install.sh backup     # config + /zteoverlay snapshot + zunlock recovery
#   ./scripts/u60/b31-install.sh fullbackup # optional whole-eMMC dump (~7.75 GB, ~40 min)
#   ./scripts/u60/b31-install.sh install    # 03 then 04; does NOT reboot
#   ./scripts/u60/b31-install.sh verify     # after reboot: sync, agent/screen, web, SMS
#   ./scripts/u60/b31-install.sh snapshot   # post-install /data+rc.local+uci snapshot
#   ./scripts/u60/b31-install.sh rollback   # remove our install, restore stock rc.local/daemon.conf
#
# Never run 01_enable_adb.sh on B31: zwrt_bsp.usb.set was removed in B28.
# Unlock is done separately with zunlock.py.
set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
GW="${GATEWAY:-192.168.0.1}"
TARGET="$ROOT/target/aarch64-unknown-linux-musl/release/zte-agent"
BACKUP_ROOT="$HOME/u60-backups"

say()  { printf '\n== %s\n' "$*"; }
ok()   { printf '[ok] %s\n' "$*"; }
warn() { printf '[warn] %s\n' "$*"; }
die()  { printf '[error] %s\n' "$*" >&2; exit 1; }

confirm() {
    local ans
    printf '%s [y/N] ' "$1"
    read -r ans
    case "$ans" in y|Y|yes|YES) return 0;; *) return 1;; esac
}

# ---- toolchain ------------------------------------------------------------

add_path() { case ":$PATH:" in *":$1:"*) ;; *) PATH="$1:$PATH";; esac; }

for d in \
    "$HOME/u60-tools/bin" \
    "$HOME"/AppData/Local/Microsoft/WinGet/Packages/Google.PlatformTools_*/platform-tools \
    "$HOME"/AppData/Local/Microsoft/WinGet/Packages/jqlang.jq_*; do
    [ -d "$d" ] && add_path "$d"
done
export PATH

command -v adb >/dev/null 2>&1 || die "adb not found. Install platform-tools (winget install Google.PlatformTools)."

adb_dev() { adb devices 2>/dev/null | grep -qw device; }
must_dev() {
    adb_dev || die "no ADB device. Check USB debugging / cable, then: adb devices"
}
sh_() { adb shell "$@" | tr -d '\r'; }
fw_version() { sh_ 'uci get zwrt_common_info.common_config.integrate_version'; }

latest_backup() {
    ls -1d "$BACKUP_ROOT"/b31-stock-* 2>/dev/null | sort | tail -1
}

# ---- check ----------------------------------------------------------------

cmd_check() {
    must_dev
    say "device"
    local id fw hw
    id="$(sh_ 'id')"
    fw="$(fw_version)"
    hw="$(sh_ 'uci get zwrt_common_info.common_config.hardware_version')"
    echo "id: $id"
    echo "firmware: $fw"
    echo "hardware: $hw"
    case "$id" in *"uid=0(root)"*) ok "root shell";; *) die "not root (uid != 0)";; esac
    case "$fw" in *B31*) ;; *) warn "firmware is not B31: $fw";; esac

    say "boot sync list: services this installer will stop"
    local s
    for s in zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect; do
        if sh_ "grep -E '(^|[[:space:]])$s([[:space:]]|$)' /etc/config/zte_topsw_daemon.conf 2>/dev/null" | grep -qv '^[[:space:]]*#'; then
            echo "  $s: ACTIVE in sync list (03/04 comment it before stopping)"
        else
            echo "  $s: not in sync list"
        fi
    done

    say "Wi-Fi"
    echo "interfaces: $(sh_ 'iw dev' | sed -n 's/.*Interface //p' | tr '\n' ' ')"
    echo "phys:       $(sh_ 'ls /sys/class/ieee80211' | tr '\n' ' ')"
    echo "wifi0:      $(sh_ 'uci -q get wireless.wifi0.disabled; uci -q get wireless.main_2g.ssid' | tr '\n' ' ')"
    echo "wifi1:      $(sh_ 'uci -q get wireless.wifi1.disabled; uci -q get wireless.main_5g.ssid' | tr '\n' ' ')"
    sh_ 'ubus list 2>/dev/null' | grep -qw zwrt_wlan && ok "zwrt_wlan present" || warn "zwrt_wlan missing"
    sh_ 'command -v wpa_supplicant >/dev/null && command -v udhcpc >/dev/null' \
        && ok "wpa_supplicant + udhcpc present" || warn "wpa_supplicant/udhcpc missing"

    say "storage"
    sh_ 'df -k /data | tail -1'
}

# ---- backup ---------------------------------------------------------------

cmd_backup() {
    must_dev
    local d
    d="$BACKUP_ROOT/b31-stock-$(date +%Y%m%d-%H%M%S)"
    mkdir -p "$d" || die "cannot create $d"
    say "snapshot -> $d"
    adb shell 'uci export' > "$d/uci-export-all.txt" || die "uci export failed"
    adb shell 'cat /etc/rc.local' > "$d/rc.local" || die "rc.local failed"
    adb shell 'cat /proc/partitions; echo ---; mount; echo ---; df -h' > "$d/partitions-mounts.txt"
    adb shell 'cat /proc/cmdline; echo; uci get zwrt_common_info.common_config.integrate_version; uci get zwrt_common_info.common_config.hardware_version' > "$d/identity.txt"
    adb shell 'tar -C /zteoverlay -cf - . 2>/dev/null' > "$d/zteoverlay.tar" || die "zteoverlay failed"
    adb shell 'md5sum /dev/mmcblk0boot0 /dev/mmcblk0boot1' > "$d/boot-md5-device.txt" 2>/dev/null
    if [ -d "$HOME/.local/share/open-u60-pro/recovery" ]; then
        cp -a "$HOME/.local/share/open-u60-pro/recovery" "$d/zte-recovery"
        ok "zunlock recovery backups copied"
    fi
    ls -lh "$d"
    ok "backup done: $d"
}

cmd_fullbackup() {
    must_dev
    local d free_kb
    d="$(latest_backup)"
    [ -n "$d" ] || die "run 'backup' first"
    free_kb=$(df -Pk "$d" | awk 'NR==2{print $4}')
    [ "${free_kb:-0}" -gt 9000000 ] || die "need >9 GB free for the image"
    warn "whole eMMC dump: ~7.75 GB, about 40 minutes. The image is for archival only;"
    warn "there is no reliable one-click write-back path."
    confirm "Start full dump into $d ?" || exit 0
    say "dumping mmcblk0"
    adb exec-out 'dd if=/dev/mmcblk0 bs=4M 2>/dev/null' > "$d/mmcblk0.img"
    say "dumping boot partitions"
    adb exec-out 'dd if=/dev/mmcblk0boot0 bs=4M 2>/dev/null' > "$d/mmcblk0boot0.img"
    adb exec-out 'dd if=/dev/mmcblk0boot1 bs=4M 2>/dev/null' > "$d/mmcblk0boot1.img"
    sha256sum "$d"/mmcblk0*.img > "$d/SHA256SUMS"
    ls -lh "$d"/mmcblk0*.img
    ok "full dump done"
}

# ---- install --------------------------------------------------------------

cmd_install() {
    must_dev
    cmd_check
    [ -x "$TARGET" ] || die "missing $TARGET — run scripts/u60/06_build_agent.sh first"
    [ -x "$(dirname "$TARGET")/openu60-screen" ] || warn "openu60-screen missing next to the agent; only the agent will be installed"

    warn "This will stop FOTA/cloud daemons and install the agent + touchscreen."
    warn "Do NOT reboot between 03 and 04."
    confirm "Continue?" || exit 0

    say "03 disable cloud / FOTA"
    "$ROOT/scripts/u60/03_disable_cloud.sh" || die "03 failed"
    say "04 deploy agent"
    "$ROOT/scripts/u60/04_deploy_agent.sh" "$TARGET" || die "04 failed"

    ok "install finished"
    echo
    echo "Next:"
    echo "  adb reboot"
    echo "  wait 60-90 s"
    echo "  ./scripts/u60/b31-install.sh verify"
}

# ---- verify ---------------------------------------------------------------

cmd_verify() {
    must_dev
    say "sync"
    sh_ 'ubus call zwrt_topsw_daemon.sync get_sync_info "{}"' || true
    say "processes"
    sh_ 'pidof zte-agent; pidof openu60-screen' || true
    say "web :9090"
    local code i
    code=""
    for i in 1 2 3 4 5 6 7 8 9 10; do
        code=$(curl -s -m 3 -o /dev/null -w '%{http_code}' "http://$GW:9090/" 2>/dev/null || true)
        [ "$code" = "200" ] && break
        sleep 2
    done
    echo "HTTP $code"
    [ "$code" = "200" ] && ok "web panel up" || warn "web panel not responding yet"

    local cred="$HOME/u60/agent-credentials.txt" pw token
    if [ -s "$cred" ]; then
        pw=$(sed -n "s/^ZTE_AGENT_PASSWORD=//p" "$cred")
    else
        printf 'agent password: '; read -rs pw; echo
    fi
    if [ -n "${pw:-}" ]; then
        token=$(curl -s -m 5 "http://$GW:9090/api/auth/login" \
            -H 'Content-Type: application/json' \
            --data-binary "{\"password\":\"$pw\"}" \
            | sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
        if [ -n "$token" ]; then
            ok "API login"
            echo "wifi: $(curl -s -m 5 "http://$GW:9090/api/wifi/status" -H "Authorization: Bearer $token" | head -c 200)"
            echo "sms:  $(curl -s -m 5 "http://$GW:9090/api/sms/capacity" -H "Authorization: Bearer $token" | head -c 200)"
        else
            warn "API login failed (check the password)"
        fi
    fi
}

# ---- snapshot -------------------------------------------------------------

cmd_snapshot() {
    must_dev
    local d
    d="$BACKUP_ROOT/b31-installed-$(date +%Y%m%d-%H%M%S)"
    mkdir -p "$d" || die "cannot create $d"
    say "snapshot -> $d"
    adb shell 'tar -C /data -cf - zte-agent openu60 local 2>/dev/null' > "$d/data.tar" || die "data tar failed"
    adb shell 'cat /etc/rc.local' > "$d/rc.local"
    adb shell 'uci export' > "$d/uci-export-all.txt"
    ls -lh "$d"
    ok "installed snapshot done"
}

# ---- rollback -------------------------------------------------------------

cmd_rollback() {
    must_dev
    local d
    d="$(latest_backup)"
    [ -n "$d" ] || die "no b31-stock-* backup found in $BACKUP_ROOT"
    [ -f "$d/rc.local" ] || die "missing $d/rc.local"
    warn "This removes /data/zte-agent and /data/openu60, restores rc.local and"
    warn "zte_topsw_daemon.conf.orig, and re-enables the stock services."
    warn "Use the stock web UI config restore for the rest."
    confirm "Rollback using $d ?" || exit 0

    say "stop agent"
    sh_ 'touch /tmp/zte-agent.stop; killall zte-agent 2>/dev/null' || true
    say "remove our files"
    sh_ 'rm -f /data/zte-agent; rm -rf /data/openu60; rm -f /data/local/tmp/start_zte_agent.sh /data/local/tmp/zte-agent-run.sh /data/local/tmp/wifi_uplink.sh /data/local/tmp/wifi_uplink_dhcp.sh /data/local/tmp/wifi_mode.conf' || true
    say "restore daemon.conf"
    sh_ 'if [ -f /data/zte_topsw_daemon.conf.orig ]; then cp /data/zte_topsw_daemon.conf.orig /etc/config/zte_topsw_daemon.conf; fi' || true
    say "restore rc.local"
    adb push "$d/rc.local" /tmp/rc.local >/dev/null || die "push rc.local failed"
    sh_ 'cp /tmp/rc.local /etc/rc.local; chmod 755 /etc/rc.local' || die "restore rc.local failed"
    say "re-enable stock services"
    sh_ 'for s in zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect; do /etc/init.d/$s enable 2>/dev/null; done' || true
    ok "rollback done; reboot to apply"
    echo "  adb reboot"
}

# ---- main -----------------------------------------------------------------

usage() {
    sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'
}

case "${1:-}" in
    check)      cmd_check ;;
    backup)     cmd_backup ;;
    fullbackup) cmd_fullbackup ;;
    install)    cmd_install ;;
    verify)     cmd_verify ;;
    snapshot)   cmd_snapshot ;;
    rollback)   cmd_rollback ;;
    ""|-h|--help|help) usage ;;
    *) die "unknown command: $1 (use check|backup|fullbackup|install|verify|snapshot|rollback)" ;;
esac