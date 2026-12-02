#!/bin/sh
# Preflight for an unverified firmware (for example the China-market B31).
# Run this BEFORE 01/02/03 and before any installer:
#
#   scripts/u60/00_preflight.sh
#
# It reads only; it changes nothing on the router. Use ADB if it is already
# enabled, otherwise an existing SSH shell (port 2222).
set -u

if command -v adb >/dev/null 2>&1 && adb devices 2>/dev/null | grep -qw device; then
    MODE=adb
    run() { adb shell "$@"; }
elif command -v ssh >/dev/null 2>&1 && ssh -p 2222 -o BatchMode=yes -o ConnectTimeout=5 root@192.168.0.1 true 2>/dev/null; then
    MODE=ssh
    run() { ssh -p 2222 -o BatchMode=yes root@192.168.0.1 "$@"; }
else
    cat <<'EOF'
No ADB device and no passwordless SSH on port 2222.

Options:
  1. scripts/u60/01_enable_adb.sh   (may be blocked on B31 — see below)
  2. If SSH already works: ssh -p 2222 root@192.168.0.1
  3. Re-run this script after one of the above works.

If 01 fails on B31, do not force it. The web method it uses is reported blocked
on B31; without ADB or SSH there is no supported install path in this repo.
EOF
    exit 1
fi

echo "preflight via $MODE"
echo

echo "===== 1. firmware ====="
run 'echo "hardware: $(uci -q get zwrt_common_info.common_config.hardware_version)"; echo "firmware: $(uci -q get zwrt_common_info.common_config.integrate_version)"; uname -a; cat /etc/openwrt_release 2>/dev/null | head -5'
echo

echo "===== 2. boot sync list (CRITICAL) ====="
echo "The installer will comment out the services it stops in this file."
echo "If a stopped service stays listed, the next boot hangs on the ZTE logo."
run 'echo "--- raw file"; cat /etc/config/zte_topsw_daemon.conf 2>/dev/null || echo "(missing)"'
echo "--- services this installer stops, and whether they are in the sync list:"
run '
for s in zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect; do
  if grep -qE "(^|[[:space:]])$s([[:space:]]|$)" /etc/config/zte_topsw_daemon.conf 2>/dev/null && \
     grep -E "(^|[[:space:]])$s([[:space:]]|$)" /etc/config/zte_topsw_daemon.conf | grep -qv "^[[:space:]]*#"; then
    echo "$s: ACTIVE in sync list (the patched installer comments it before stopping)"
  else
    echo "$s: not in sync list"
  fi
done'
echo

echo "===== 3. init scripts and overlay whiteouts ====="
run 'ls /etc/init.d 2>/dev/null | grep -E "^(zte_|scp_agent)" | tr "\n" " "; echo; echo "--- whiteouts:"; ls -la /zteoverlay/etc-upper_a/rc.d/ 2>/dev/null | grep "^c" || echo "(none)"; echo "--- stock UI:"; pidof zte_topsw_devui; ls -l /usr/bin/zte_topsw_devui /usr/bin/mtdev2tuio.sh 2>/dev/null || echo "(stock UI paths missing)"'
echo

echo "===== 4. Wi-Fi implementation ====="
echo "The agent expects ZTE/OpenWrt wireless sections wifi0/wifi1, main_2g/main_5g,"
echo "guest_2g/guest_5g, an AP on wlan0/wlan2, and a spare phy for a wlan4 station."
run '
echo "--- ubus objects"; ubus list 2>/dev/null | grep -E "zwrt_wlan|network.wireless|zwrt_bsp|zwrt_data" | tr "\n" " "; echo
echo "--- wireless sections"; uci show wireless 2>/dev/null | cut -d= -f1 | cut -d. -f2 | sort -u | tr "\n" " "; echo
echo "--- expected keys"; for k in wifi0.disabled wifi0.channel wifi1.disabled wifi1.channel main_2g.ssid main_5g.ssid guest_2g.ssid main_2g.encryption; do printf "%s=" "$k"; uci -q get "wireless.$k" || printf "(missing)"; echo; done
echo "--- interfaces"; iw dev 2>/dev/null | sed -n "s/.*Interface \([^ ]*\).*/\1/p" | tr "\n" " "; echo
echo "--- phys"; ls /sys/class/ieee80211 2>/dev/null | tr "\n" " "; echo
echo "--- tools"; for b in wpa_supplicant udhcpc iw ubus uci; do printf "%s: " "$b"; command -v "$b" || echo MISSING; done
echo "--- zwrt_wlan report (first 300 bytes)"; ubus call zwrt_wlan report "{}" 2>&1 | head -c 300; echo
echo "--- zte_mbb.wifi"; uci -q show zte_mbb 2>/dev/null | grep -E "wifi|ssid|key" | head -10 || echo "(none)"
'
echo

echo "===== 5. modem / AT / storage ====="
run 'for p in /dev/at_mdm0 /dev/at_mdm1 /dev/at_mdm2; do [ -e "$p" ] && echo "$p: present" || echo "$p: missing"; done; echo "--- /data"; df -k /data | tail -1; echo "--- uptime"; cat /proc/uptime'
echo

echo "===== summary ====="
cat <<'EOF'
Read section 2 first:
  - Every "ACTIVE in sync list" service is fine WITH the patched 03/04 scripts:
    they comment the line before stopping the service.
  - If the sync list contains a service this installer does NOT stop, that is
    fine too; it is left alone.
  - If you reboot between 03 and 04 with an uncommented stopped service, the
    router hangs on the logo. Always run 03 then 04 without rebooting between.

Read section 4:
  - wifi0/wifi1 + main_2g/main_5g + guest_2g/guest_5g must exist, and wlan0/wlan2
    must be interfaces. If B31 uses different section or interface names, the
    WiFi page and the repeater script will not work unchanged.
  - If `ubus call zwrt_wlan report` is missing or has a different shape, the
    web WiFi page needs a port. Send the output to the maintainer.
  - If there is no spare phy for a managed interface, Wi-Fi uplink cannot be
    created without changing wifi_uplink.sh.

Back up before touching anything: scripts/u60/02_backup.sh <dir>
EOF