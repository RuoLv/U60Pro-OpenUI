# U60 Pro Web 管理面板

ZTE U60 Pro 的管理面板。纯静态 SPA（React 18 + TypeScript + Tailwind CSS v4），构建为**单个 HTML 文件**，通过 `include_str!` 嵌入 zte-agent 二进制，由 agent 直接在 `9090` 端口提供服务——设备上无需额外的 Web 服务器。

## 功能

- 概览：信号、实时速率、电池、CPU/内存/温度、流量、客户端、进程
- 信号监测、移动网络、频段小区
- Wi-Fi 总开关、2.4G/5G、访客网络
- 路由设置：DNS/DoH、LAN、防火墙、端口转发、VPN、QoS、APN
- SIM 卡：信息/IMEI、PIN/PUK、USSD、STK
- 设备管理：重启/出厂、省电、快速启动、充电限制、USB
- 工具箱：AT 终端、测速、LAN 测速、定时任务、进程管理
- 登录（与触摸屏、HTTP API 共用管理密码）

Wi-Fi 中继/客户端模式在路由器触摸屏的「上网方式」页操作。

## 开发

```bash
pnpm install
pnpm dev        # http://localhost:5173，/api 代理到 http://192.168.0.1:9090
                # 可用 ZTE_AGENT_URL 环境变量覆盖目标设备
```

## 构建

```bash
pnpm build      # tsc 检查 + vite 构建（vite-plugin-singlefile）
                # 产物输出到 ../zte-agent/web-dist/index.html
```

随后 `cargo build --release -p zte-agent` 会把该文件嵌入二进制。

部署到设备（构建前端 + 交叉编译 + 推送 + 重启）：

```bash
./deploy.sh <管理密码>
```

部署完成后访问 `http://192.168.0.1:9090/`。
