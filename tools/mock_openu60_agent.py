#!/usr/bin/env python3
"""Mock of the OpenUI agent's OpenU60 compatibility layer.

Serves the paths `web-admin-openu60` and `screen-openu60` call, with the field
shapes `agent/src/openu60_*.rs` emits. State that the UIs mutate (charge limit,
Wi-Fi uplink, USB mode) is kept in memory so an interaction can be followed end
to end without the device.

Deliberately NOT a general mock: it exists to check the compatibility contract.
Unknown paths answer 404 with the same envelope as the agent.

Usage:  python3 tools/mock_openu60_agent.py [--port 9090] [--password test]
"""
import argparse
import json
import random
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BOOT = time.time()
STATE = {
    "charge_limit_enabled": False,
    "charge_limit": 80,
    "hysteresis": 5,
    "charging_stopped": False,
    "capacity": 57,
    "usb_mode": "rndb" if False else "rndis",
    "powerbank": False,
    "tokens": {},
}
TOKEN = "mock-token"


def ok(data):
    return 200, {"ok": True, "data": data}


def bad(code, message):
    return code, {"ok": False, "error": message}


def signal():
    return {
        "network_provider": "CMCC", "network_provider_fullname": "China Mobile",
        "network_type": "SA", "signalbar": 4, "domain_stat": "PS_ONLY",
        "nr5g_action_band": "n41", "nr5g_bandwidth": "100", "nr5g_rsrp": -97,
        "nr5g_snr": "11.0", "nr5g_rssi": -86, "nr5g_rsrq": -11, "nr5g_pci": 975,
        "lte_rsrp": 0, "lte_rsrq": 0, "lte_rssi": 0, "lte_snr": "",
        "lteca": "", "nrca": "", "rmcc": 460, "nitz_timezone": 32,
        "nr5g_cell_id": 47784046703, "nr5g_action_channel": 504990,
        "wan_active_band": "41", "wan_active_channel": 504990, "lte_pci": "",
        "net_select": "WL_AND_5G", "net_select_mode": "auto_select",
        "gw_band_lock": "0x7fffffffffffffff", "lte_band_lock": "0x87e29a0e00df",
    }


def charge_control():
    return {
        "available": True, "battery_available": True, "charger_available": True,
        "charging_stopped": STATE["charging_stopped"],
        "battery_status": "Charging", "capacity": STATE["capacity"],
        "charge_limit_enabled": STATE["charge_limit_enabled"],
        "charge_limit": STATE["charge_limit"], "hysteresis": STATE["hysteresis"],
        "manual_override": False, "last_error": None,
    }


def charger():
    # B31 shape: zwrt_bsp.charger list passthrough.
    return {
        "charger_connect": 1, "charger_type": 9, "charge_status": 3,
        "direct_power_supply_mode": "enable" if STATE["charging_stopped"] else "disable",
        "otg_powerbank_state": 1 if STATE["powerbank"] else 0,
        "ui_charger_type": 3, "is_required_ac_adapter": 0,
    }


def wifi_status():
    return {
        "ssid_2g": "Lemon2.4G", "ssid_5g": "Lemon_5G", "hidden_2g": "0", "hidden_5g": "0",
        "channel_2g": "0", "channel_5g": "0", "actual_channel_2g": "11", "actual_channel_5g": "36",
        "htmode_2g": "EHT40", "htmode_5g": "EHT160", "hwmode_2g": "11beg", "hwmode_5g": "11bea",
        "actual_bw_2g": "40 MHz", "actual_bw_5g": "160 MHz",
        "bandwidth_options_2g": ["EHT20", "EHT40"],
        "bandwidth_options_5g": ["EHT20", "EHT40", "EHT80", "EHT160"],
        "encryption_2g": "sae-mixed", "encryption_5g": "sae-mixed",
        "has_key_2g": True, "has_key_5g": True, "key_2g": "secret", "key_5g": "secret",
        "radio2_disabled": "0", "radio5_disabled": "0", "country_code": "CN",
        "clients_2g": 0, "clients_5g": 0, "clients_total": 0,
        "guest_disabled_2g": "1", "guest_disabled_5g": "1", "guest_ssid": "ZTE_7A7B13_Guest",
    }


def dashboard():
    return {
        "battery": {"capacity": STATE["capacity"], "current_ua": -2563,
                    "status": "Charging", "temperature": 350, "voltage_uv": 4112921},
        "charge_control_error": None,
        "cpu": {"cores": [9.4, 8.6, 10.2, 8.3], "overall": 9.1},
        "data_usage": {"clear_date_record": "2026/11/06",
                       "cycle": {"rx_bytes": 114047201956, "tx_bytes": 14645353184,
                                 "rx_packets": 88167685, "tx_packets": 58709649, "time_secs": 1224019},
                       "day": {"rx_bytes": 4926268394, "tx_bytes": 527349802,
                               "rx_packets": 4365463, "tx_packets": 1566284, "time_secs": 69259},
                       "month": {"rx_bytes": 114047201956, "tx_bytes": 14645353184,
                                 "rx_packets": 88167685, "tx_packets": 58709649, "time_secs": 1224019}},
        "memory": {"total_kb": 1628400, "available_kb": 824424, "used_kb": 803976,
                   "free_kb": 480344, "buffers_kb": 17396, "cached_kb": 344244, "usage_pct": 49.4},
        "speed": {"rx_speed": 103.6, "tx_speed": 12.4, "max_rx_speed": 514.8,
                  "max_tx_speed": 114.2, "rx_bytes": 391300, "tx_bytes": 876818, "elapsed_ms": 15014},
        "sms": {"unread": 0},
        "wifi": {"clients_total": 0},
        "uptime_secs": int(time.time() - BOOT) + 384200,
    }


def thermal():
    return {"cpuss_temp": 43.7, "sensors": {"available": True, "battery": 35.0,
            "cpu_0": 43.3, "cpu_1": 43.3, "cpu_2": 43.7, "cpu_3": 42.9,
            "eth_phy": 44.1, "modem": 42.9, "pmic": 42.87, "sdr": 37.0,
            "usb": 38.0, "xo_therm": 39.4}}


def data_usage():
    return {"clear_date_record": "2026/11/06",
            "day": {"rx_bytes": 4926268394, "tx_bytes": 527349802},
            "month": {"rx_bytes": 114047201956, "tx_bytes": 14645353184},
            "cycle": {"rx_bytes": 114047201956, "tx_bytes": 14645353184}}


ROUTES_GET = {
    "/api/dashboard": dashboard,
    "/api/battery": lambda: {"capacity": STATE["capacity"], "current_ua": -2563,
                             "status": "Charging", "temperature": 350, "voltage_uv": 4112921},
    "/api/device": lambda: {"auth": {"pin_enabled": False}, "hostname": "OpenWrt",
                            "kernel": "Linux version 5.15.194-perf", "model": "MU5250"},
    "/api/device/system": lambda: {"hostname": "OpenWrt", "kernel": "Linux version 5.15.194-perf"},
    "/api/device/charger": charger,
    "/api/device/charge-control": charge_control,
    "/api/device/thermal": thermal,
    "/api/device/fast-boot": lambda: {"fast_boot": "1"},
    "/api/device/auto-sleep": lambda: {"enabled": False, "status": "wakeup", "timeout": "60"},
    "/api/cpu": lambda: {"cores": [9.2, 9.8, 11.6, 8.2], "overall": 9.7},
    "/api/memory": lambda: {"total_kb": 1628400, "available_kb": 824424, "used_kb": 803976,
                            "free_kb": 480344, "buffers_kb": 17396, "cached_kb": 344244, "usage_pct": 49.4},
    "/api/network/signal": signal,
    "/api/network/speed": lambda: {"rx_speed": 103.6, "tx_speed": 12.4, "max_rx_speed": 514.8,
                                   "max_tx_speed": 114.2, "rx_bytes": 391300, "tx_bytes": 876818,
                                   "elapsed_ms": 15014},
    "/api/network/clients": lambda: {"clients": []},
    "/api/network/traffic": lambda: [{"name": "rmnet_data0", "rx_bytes": 391300, "tx_bytes": 876818}],
    "/api/data-usage": data_usage,
    "/api/system/time": lambda: {"local": time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime()),
                                 "utc": int(time.time()), "zone": "UTC", "offset_minutes": 0,
                                 "offset_label": "UTC+00:00", "time_auto": True, "tz_mode": "auto",
                                 "source": "utc", "last_sync": 0, "last_sync_error": "",
                                 "last_sync_server": "", "manual_zone": "", "network_offset_minutes": None,
                                 "phone_zone": ""},
    "/api/system/timezones": lambda: {"zones": [{"name": "Asia/Shanghai", "offset_minutes": 480},
                                                {"name": "UTC", "offset_minutes": 0}]},
    "/api/sim/info": lambda: {"Operator": "", "Operator2": "CMCC", "current_sim_slot": "2",
                              "modem_main_state": "modem_init_ok", "Language": "en", "devui_get_sim_info": "",
                              "mdm_mcc": "", "mdm_mnc": ""},
    "/api/sim/imei": lambda: {"imei": "000000000000000"},
    "/api/sim/lock-trials": lambda: {"available_trials": "0", "ret": 0},
    "/api/sms/capacity": lambda: {"sms_dev_unread_num": 0, "sms_nv_draftbox_total": 0,
                                  "sms_nv_rev_total": 25, "sms_nv_send_total": 1, "sms_nv_total": 100,
                                  "sms_nvused_total": 0, "sms_sim_draftbox_total": 0, "sms_sim_rev_total": 0,
                                  "sms_sim_send_total": 0, "sms_sim_total": 0, "sms_sim_unread_num": 0},
    "/api/sms/forward/config": lambda: {"config": {"delete_after_forward": False, "enabled": False,
                                                   "mark_read_after_forward": False}},
    "/api/sms/forward/log": lambda: [],
    "/api/router/firewall": lambda: {"dmz_enable": "0", "dmz_hostname": "", "dmz_ip": "",
                                     "domain_filter_policy": "", "firewall_enable": "1", "level": "",
                                     "macipport_filter_enable": "0", "macipport_filter_policy": "ACCEPT",
                                     "nat_enable": "1", "portforward_enable": "0", "portmapping_enable": "0",
                                     "porttrigger_enable": "", "remote_web_access_enable": "0", "wan_ping_enable": "0"},
    "/api/router/firewall/filter-rules": lambda: {},
    "/api/router/firewall/port-forward": lambda: {},
    "/api/router/firewall/upnp": lambda: {"enable_natpmp": "0", "enable_upnp": "0", "enabled": "0",
                                          "notify_interval": "60", "ttl": ""},
    "/api/router/domain-filter": lambda: {},
    "/api/router/dns": lambda: {"dns_mode": "auto", "ipv6_wan_prefer_dns_manual": "",
                                "ipv6_wan_s": ""},
    "/api/router/lan": lambda: {"dhcp_enable": "1", "dhcp_end": "192.168.0.253", "dhcp_lease_time": "86400",
                                "dhcp_star": "192.168.0.10"},
    "/api/router/qos": lambda: {"qos_switch": "0"},
    "/api/router/vpn": lambda: {"alg_sip_enable": "1"},
    "/api/router/apn/auto-profiles": lambda: {"apnListArray": []},
    "/api/router/apn/mode": lambda: {"apn_mode": 0},
    "/api/router/apn/profiles": lambda: {"apnListArray": [{"cid": 0, "extraInt1": 0, "isEnable": True,
                                                           "isValid": 0, "password": "", "username": "",
                                                           "apn": "cmnet", "pdpType": "IPV4V6"}]},
    "/api/doh/status": lambda: {"config": {"cache_enabled": True, "cache_max_entries": 512,
                                           "enabled": False, "listen_addr": "127.0.0.1:5353",
                                           "timeout_ms": 3000, "upstream_url": "https://1.1.1.1/dns-query"},
                                "running": False,
                                "stats": {"cache_entries": 0, "cache_hits": 0, "cache_misses": 0,
                                          "queries_total": 0}},
    "/api/doh/cache": lambda: [],
    "/api/lan/ping": lambda: {},
    "/api/scheduler/jobs": lambda: [],
    "/api/wifi/status": wifi_status,
    "/api/wifi/guest": lambda: {"disabled_2g": "1", "disabled_5g": "1", "encryption": "none",
                                "guest_active_time": "240", "ssid": "ZTE_Guest", "key": ""},
    "/api/usb/status": lambda: {"mode": "factory" if STATE["usb_mode"] == "debug" else STATE["usb_mode"],
                                "active_mode": STATE["usb_mode"],
                                "composition_functions": ["cser.dun.0", "cser.nmea.1", "ffs.adb",
                                                          "ffs.diag", "gsi.dpl", "gsi.rndis",
                                                          "mass_storage.0", "qdss.qdss_mdm"],
                                "configfs": {"gsi_ecm": True, "gsi_rndis": True, "ncm": True, "present": True},
                                "connect": 1, "default_mode": "ecm", "experimental_modes": ["ncm"],
                                "interfaces": {"ecm0": False, "ncm0": False},
                                "bridge": {"members": ["rndis0", "wlan0", "wlan2"], "name": "br-lan"},
                                "typec_cc": "cc2"},
    "/api/usb/powerbank": lambda: {"state": 1 if STATE["powerbank"] else 0},
    "/api/at/port": lambda: {"available": True, "port": "/dev/at_mdm0"},
    "/api/modem/data": lambda: {"cid": 1, "connect_fail_count": 0, "connect_mode": 1,
                                "connect_status": "ipv4_ipv6_connected"},
    "/api/modem/status": lambda: {"operate_mode": "ONLINE"},
    "/api/modem/scan/results": lambda: {"m_netselect_contents": ""},
    "/api/modem/scan/status": lambda: {"m_netselect_status": ""},
    "/api/modem/register/result": lambda: {"m_netselect_result": ""},
    "/api/cell/neighbors/lte": lambda: {"lte_nbr_contents": ""},
    "/api/cell/neighbors/nr": lambda: {"nr5g_nbr_contents": ""},
    "/api/cell/stc/params": lambda: {"lte_collect_timer": "20", "lte_whitelist_max": "40",
                                     "nrsa_collect_timer": "20", "nrsa_whitelist_max": "40"},
    "/api/cell/stc/status": lambda: {"available": "1", "lte_timer": "0", "lte_whitelist_count": "0",
                                     "nr_timer": "0", "nr_whitelist_count": "0"},
    "/api/cell/signal-detect/progress": lambda: {"progress": "", "quality": ""},
    "/api/cell/signal-detect/results": lambda: {},
    "/api/network/lan-status": lambda: {"available": True, "device": "br-lan", "autostart": True,
                                        "delegation": True, "data": {}},
    "/api/network/wan": lambda: {"available": True, "autostart": False, "delegation": True,
                                 "data": {}, "dns-search": []},
    "/api/network/wan6": lambda: {"available": True, "autostart": False, "delegation": True,
                                  "data": {}, "dns-search": []},
    "/api/device/battery-info": lambda: {"capacity": STATE["capacity"], "voltage_uv": 4112921,
                                          "current_ua": -2563, "temperature": 350, "status": "Charging"},
    "/api/speedtest/servers": lambda: [{"country": "China", "host": "speedtest.example:8080",
                                         "id": 1, "name": "Example"}],
    "/api/speedtest/progress": lambda: {"download_bytes": 0, "download_mbps": None, "error": None,
                                         "jitter_ms": None, "live_speed": 0, "phase": "idle",
                                         "progress": 0, "upload_mbps": None},
    "/api/stk/menu": lambda: {"busy": False, "command_id": "1", "items": [], "reason": "",
                               "source": "qualcomm_ril", "status": "ready", "supported": None,
                               "transport_available": True, "type": "status"},
    "/api/stk/session": lambda: {"busy": False, "command_id": "1", "items": [], "reason": "",
                                  "source": "qualcomm_ril", "status": "ready", "supported": None,
                                  "transport_available": True, "type": "status"},
}

ROUTES_SEND = {
    "/api/auth/login": lambda body: ok({"token": TOKEN}),
    "/api/sms/list": lambda body: ok({"messages": []}),
    "/api/device/charge-control": None,  # handled below
    "/api/usb/mode": None,
}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def _send(self, code, payload):
        body = json.dumps(payload).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Headers", "Authorization, Content-Type, X-Confirm")
        self.send_header("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS")
        self.end_headers()
        self.wfile.write(body)

    def _authorized(self):
        if self.path.startswith("/api/auth/login"):
            return True
        auth = self.headers.get("Authorization", "")
        return auth == f"Bearer {TOKEN}"

    def do_OPTIONS(self):
        self._send(200, {})

    def _body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}") if n else {}

    def do_GET(self):
        if not self._authorized():
            return self._send(401, {"ok": False, "error": "unauthorized"})
        path = self.path.split("?")[0]
        fn = ROUTES_GET.get(path)
        if fn is None:
            return self._send(404, {"ok": False, "error": "not found"})
        self._send(*ok(fn()))

    def do_POST(self):
        self._send(*self._mutate("POST"))
    def do_PUT(self):
        self._send(*self._mutate("PUT"))
    def do_DELETE(self):
        self._send(*self._mutate("DELETE"))

    def _mutate(self, method):
        if not self._authorized():
            return 401, {"ok": False, "error": "unauthorized"}
        path = self.path.split("?")[0]
        body = self._body()
        if path == "/api/auth/login":
            if body.get("password") == PASSWORD:
                return ok({"token": TOKEN})
            return bad(401, "invalid credentials")
        if path == "/api/device/charge-control":
            return self._charge_control(body)
        if path == "/api/usb/powerbank":
            STATE["powerbank"] = bool(body.get("state"))
            return ok({"state": 1 if STATE["powerbank"] else 0})
        if path == "/api/usb/mode":
            STATE["usb_mode"] = "debug" if body.get("mode") == "debug" else "rndis"
            return ok({"mode": body.get("mode"), "changed": True})
        return 200, {"ok": True, "data": {}}

    def _charge_control(self, body):
        # Mirrors ChargeLimitEnforcer::update: validate, apply, persist order.
        enabled = body.get("charge_limit_enabled", STATE["charge_limit_enabled"])
        limit = body.get("charge_limit", STATE["charge_limit"])
        hyst = body.get("hysteresis", STATE["hysteresis"])
        if not isinstance(limit, int) or not 50 <= limit <= 100:
            return bad(503, "limit must be 50-100 and hysteresis must be 1-20")
        if not isinstance(hyst, int) or not 1 <= hyst <= 20:
            return bad(503, "limit must be 50-100 and hysteresis must be 1-20")
        STATE["charge_limit_enabled"] = bool(enabled)
        STATE["charge_limit"] = limit
        STATE["hysteresis"] = hyst
        STATE["charging_stopped"] = bool(enabled) and STATE["capacity"] >= limit
        return ok(charge_control())


PASSWORD = "test"

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=9090)
    ap.add_argument("--password", default="test")
    args = ap.parse_args()
    PASSWORD = args.password
    print(f"mock OpenU60 agent on http://127.0.0.1:{args.port} (password {PASSWORD!r})")
    ThreadingHTTPServer(("127.0.0.1", args.port), Handler).serve_forever()
