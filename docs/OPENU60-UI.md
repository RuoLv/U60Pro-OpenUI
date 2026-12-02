# OpenU60 UI on the OpenUI agent (B31)

This branch starts moving the OpenU60 interfaces onto the B31-capable OpenUI agent:

| Path | What it is | State |
|---|---|---|
| `web-admin-openu60/` | The OpenU60 React panel (single-file build) | builds; API adapter pending |
| `screen-openu60/` | The OpenU60 touchscreen (Rust, DRM/KMS) | source added; agent integration pending |
| `deploy-dashboard-openu60.sh` | Builds the panel and deploys it to `/data/www` | ready |
| `agent/src/openu60_compat.rs` | Maps OpenU60 UI paths onto the OpenUI agent | added |
| `agent/src/openu60_clock.rs` | Time settings for the OpenU60 UI | added |

Both apps are self-contained; the reference `web-app/` and C `screen/` are untouched.

## Build

```bash
cd web-admin-openu60
pnpm install --frozen-lockfile
pnpm build                 # -> dist/index.html (all JS/CSS inlined)
```

The panel is served by the dashboard uhttpd on `:8080`; its API base is
`http://<router>:9090`.

```bash
cd screen-openu60
cargo build --release --target aarch64-unknown-linux-musl -p openu60-screen
```

## API adapter still required

The panel and screen were written against the OpenU60 agent API. The OpenUI agent
already implements many of the same paths but not all of them, and some response
shapes differ. The remaining work is an adapter in `agent/src/` that:

1. Serves the panel's endpoints:
   - `/api/network/signal`, `/api/network/speed`, `/api/network/clients`
   - `/api/device`, `/api/battery`, `/api/cpu`, `/api/memory`,
     `/api/device/thermal`, `/api/device/charger`, `/api/device/charge-control`
   - `/api/data-usage`, `/api/system/time`, `/api/system/timezones`
   - `/api/wifi/wan/{status,scan,mode,connect,disconnect}`
   - `/api/sms/{capacity,list,send,delete,read}`
   - `/api/at/{send,port}`, `/api/scheduler/*`, `/api/speedtest/*`,
     `/api/lan/*`, `/api/doh/*`, `/api/router/firewall/*`
2. Maps them to the OpenUI modules (`wifi_uplink`, `sms`, `usb`, `cell`,
   `router`, `network_ext`, `handlers`) or to the same ubus/UCI calls.
3. Serves `screen-openu60`'s polling subset. The screen expects
   `/api/wifi/wan/*`, `/api/usb/*`, `/api/device/charge-control`, `/api/sms/*`
   and the status endpoints above.
4. Stops the stock `openui-screen` supervisor when the OpenU60 screen owns the
   display, or runs `openu60-screen watch` instead.

The adapter now covers the touchscreen loop and the main web pages:

- status: `/api/battery`, `/api/network/signal`, `/api/network/speed`,
  `/api/network/traffic`, `/api/data-usage`, `/api/device/system`,
  `/api/device/thermal`, `/api/system/time`, `/api/system/timezones`
- SMS: `/api/sms/capacity`, `/api/sms/list`, `/api/sms/send`,
  `/api/sms/delete`, `/api/sms/read` (B31 plain UCS-2 path)
- Wi-Fi: `/api/wifi/guest`, `/api/wifi/wan/{status,scan,mode,connect,disconnect}`
  (mapped to the OpenUI uplink; it always keeps the hotspot, so the OpenU60
  "client" mode behaves as repeater)
- USB: `/api/usb/mode` (B31: `user` = current RNDIS; `debug` = current usb_op
  state; `charging` returns 501)

Still missing / partial:

- OpenU60 screens for Cells, Router and Tools call endpoints the OpenUI agent
  does not expose (neighbour scans, STC, firewall/QoS/VPN/domain filter,
  scheduler, speed test, LAN test, DoH cache). Those pages need either a
  port of the corresponding OpenU60 modules or a smaller UI.
- The OpenUI agent supervises its own C `openui-screen`. The OpenU60 screen must
  be installed at `/data/openu60/screen/openu60-screen` and started by the
  deployment script, with the stock supervisor disabled.

## B31 notes carried over from the reference

- The USB debug RPC (`zwrt_bsp.usb.set`) was removed in B28/B31. ADB is enabled
  by the `usb_op` line in `rc.local`; do not write it live.
- B31 SMS is plain UCS-2 hex, not the STD firmware's AES fields.
- B31 Wi-Fi uses one phy (`phy0`) for both APs; the reference uplink creates a
  managed station interface on the same phy.
