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
   - `/api/sms/{capacity,list,send,delete,read}`
   - `/api/at/{send,port}`, `/api/scheduler/*`, `/api/speedtest/*`,
     `/api/lan/*`, `/api/doh/*`, `/api/router/firewall/*`
2. Maps them to the OpenUI modules (`sms`, `usb`, `cell`,
   `router`, `network_ext`, `handlers`) or to the same ubus/UCI calls.
3. Serves `screen-openu60`'s polling subset. The screen expects
   `/api/usb/*`, `/api/device/charge-control`, `/api/sms/*`
   and the status endpoints above.
4. Stops the stock `openui-screen` supervisor when the OpenU60 screen owns the
   display, or runs `openu60-screen watch` instead.

The adapter covers every concrete `/api/` path used by `web-admin-openu60` and
`screen-openu60`. Added modules:

| Module | Purpose |
|---|---|
| `openu60_compat.rs` | status, SMS, Wi-Fi guest, USB mode |
| `openu60_routes.rs` | cells, router/firewall, modem, device extras, speed/LAN/scheduler, SIM/USSD/STK, DoH, SMS forwarding |
| `openu60_clock.rs` | time settings |
| `openu60_cell.rs` / `openu60_router.rs` / `openu60_modem.rs` | OpenU60 implementations |
| `openu60_sim.rs` / `openu60_telephony.rs` / `stk/` | SIM PIN, USSD, STK |
| `openu60_speedtest.rs` / `openu60_lan.rs` / `openu60_scheduler.rs` | tools |
| `openu60_sms_forward.rs` | SMS forwarding |
| `doh/` | DoH proxy |
| `openu60_screen_watch.rs` | supervises the OpenU60 Rust screen |

Deployment helpers:

- `deploy-dashboard-openu60.sh` — builds and deploys the web panel.
- `deploy-screen-openu60.sh` — installs the Rust screen and disables the C screen.

The original OpenU60 section below is kept for reference:

- status: `/api/battery`, `/api/network/signal`, `/api/network/speed`,
  `/api/network/traffic`, `/api/data-usage`, `/api/device/system`,
  `/api/device/thermal`, `/api/system/time`, `/api/system/timezones`
- SMS: `/api/sms/capacity`, `/api/sms/list`, `/api/sms/send`,
  `/api/sms/delete`, `/api/sms/read` (B31 plain UCS-2 path)
- Wi-Fi: `/api/wifi/guest`, `/api/wifi/status`
- USB: `/api/usb/mode` (B31: `user` = current RNDIS; `debug` = current usb_op
  state; `charging` returns 501)

Known limitation:

- Wi-Fi relay is not implemented. The B31 driver allows at most two vdevs on
  `phy0` (one AP + one managed), so a client interface cannot coexist with the
  2.4G and 5G hotspots. Both the OpenU60 and OpenUI relay paths were removed;
  `/api/wifi/wan/*` and `/api/wifi/uplink*` no longer exist.
- B31 USB debug is controlled by `usb_op`; the compatibility route reports the
  current state and refuses live switching, as required by the reference
  safety notes.

## B31 notes carried over from the reference

- The USB debug RPC (`zwrt_bsp.usb.set`) was removed in B28/B31. ADB is enabled
  by the `usb_op` line in `rc.local`; do not write it live.
- B31 SMS is plain UCS-2 hex, not the STD firmware's AES fields.
- B31 Wi-Fi uses one phy (`phy0`) for both APs. `iw phy phy0 info` limits every
  combination to `total <= 2`, so adding a managed vdev next to both hotspots
  fails with ENOSPC (-28). The driver also sometimes reports -28 while the vdev
  is created; check `/sys/class/net/<iface>`, not the exit code.
