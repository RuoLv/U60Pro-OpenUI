# Security Policy

## Scope

This policy applies to the code in this repository (zte-agent, openu60-screen, web-admin and the installers). It does **not** cover ZTE firmware or hardware vulnerabilities — please report those directly to ZTE.

## Reporting a Vulnerability

If you discover a security vulnerability in this project, please report it responsibly:

1. **Do not** open a public GitHub issue.
2. Email **jesthersilvestre@yahoo.com** with:
   - A description of the vulnerability
   - Steps to reproduce
   - Potential impact
3. You will receive an acknowledgement within 72 hours.
4. A fix will be developed privately and disclosed once a patch is available.

## Supported Versions

Only the latest release on the `main` branch is actively supported with security updates.

## Security Considerations

- `zte-agent` binds to `0.0.0.0:9090` on the device LAN — it is intended for local network use only and should not be exposed to the internet.
- The agent requires a management password (`ZTE_AGENT_PASSWORD`); without it, the API is unauthenticated — do not run it that way.
- The touchscreen talks to the agent over loopback with a per-start token in `/tmp/openu60-local.token` (0600).
- SSH credentials and device access tokens should never be committed to the repository.
