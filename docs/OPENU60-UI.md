# OpenU60 UI on the OpenUI agent (B31)

This branch starts moving the OpenU60 interfaces onto the B31-capable OpenUI agent:

| Path | What it is | State |
|---|---|---|
| `web-admin-openu60/` | The OpenU60 React panel (single-file build) | builds; API adapter pending |
| `screen-openu60/` | The OpenU60 touchscreen (Rust, DRM/KMS) | source added; agent integration pending |
| `deploy-dashboard-openu60.sh` | Builds the panel and deploys it to `/data/www` | ready |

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

Until that adapter lands, the panel and screen build but do not talk to the
OpenUI agent correctly. The deployment scripts are ready so the adapter can be
tested in place.

## B31 notes carried over from the reference

- The USB debug RPC (`zwrt_bsp.usb.set`) was removed in B28/B31. ADB is enabled
  by the `usb_op` line in `rc.local`; do not write it live.
- B31 SMS is plain UCS-2 hex, not the STD firmware's AES fields.
- B31 Wi-Fi uses one phy (`phy0`) for both APs; the reference uplink creates a
  managed station interface on the same phy.
