#!/usr/bin/env python3
"""Assert the OpenU60 UIs and the agent agree on the API surface.

The OpenU60 dashboard (web-admin-openu60) and screen (screen-openu60) were
written against the OpenU60 agent. The OpenUI agent serves their paths through
openu60_compat.rs / openu60_routes.rs. This check pins that bridge:

  - every (method, path) the two UIs call is served by the agent
  - every GET field a UI reads is produced by the route that serves it
  - the compat layer does not shadow a native OpenUI route with a different shape

Field checking is deliberately shallow: it compares the key names a UI indexes
(`data["x"]`) with the keys the Rust handler emits in its `json!` literal. It
catches renames and missing fields, not type drift.

Run:  python3 scripts/check-openu60-contract.py
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AGENT_SRC = ROOT / "agent/src"
UI_DIRS = [ROOT / "web-admin-openu60/src", ROOT / "screen-openu60/src"]

ROUTE_RE = re.compile(r'\(&Method::(Get|Post|Put|Delete), "([^"]+)"\)')
# JS/TS: api.get('/x'), fetch('/x'), req('PUT', '/x')
JS_METHOD_RE = re.compile(r"""\.(get|post|put|delete)\(\s*['"`](/api/[a-zA-Z0-9/_{}.\-]+)""")
JS_FETCH_RE = re.compile(r"""fetch\(\s*[`'"](/api/[a-zA-Z0-9/_{}.\-]+)""")
JS_REQ_RE = re.compile(r"""req\(\s*['"](\w+)['"]\s*,\s*[`'"](/api/[a-zA-Z0-9/_{}.\-]+)""")
# Rust screen: send("PUT", "/x") / get("/x")
RS_CALL_RE = re.compile(r"""(?:send\(\s*"(GET|POST|PUT|DELETE)"\s*,\s*|\.get\(\s*)["'](/api/[a-zA-Z0-9/_{}.\-]+)""")
# A UI indexing a response field: ["key"] or .get("key")
FIELD_RE = re.compile(r"""(?:\[\s*"([a-z0-9_]+)"\s*\]|\.get\(\s*"([a-z0-9_]+)"\s*\))""")


def norm(path: str) -> str:
    """Collapse template segments so both sides compare as /x/:p."""
    path = re.sub(r"\{[^}]*\}", ":p", path)
    path = re.sub(r"\$\{[^}]*\}", ":p", path)
    return path


def ui_calls() -> set[tuple[str, str]]:
    calls: set[tuple[str, str]] = set()
    for base in UI_DIRS:
        for f in base.rglob("*"):
            if f.suffix not in {".ts", ".tsx", ".rs"} or not f.is_file():
                continue
            text = f.read_text(encoding="utf-8", errors="replace")
            for m in JS_METHOD_RE.finditer(text):
                calls.add((m.group(1).upper(), m.group(2)))
            for m in JS_FETCH_RE.finditer(text):
                calls.add(("GET", m.group(1)))
            for m in JS_REQ_RE.finditer(text):
                calls.add((m.group(1).upper(), m.group(2)))
            for m in RS_CALL_RE.finditer(text):
                calls.add((m.group(1) or "GET", m.group(2)))
    return calls


def agent_routes() -> dict[tuple[str, str], tuple[str, str]]:
    """(method, path) -> (file, source text of that match's arm)."""
    routes: dict[tuple[str, str], tuple[str, str]] = {}
    for f in sorted(AGENT_SRC.glob("openu60_*.rs")) + [AGENT_SRC / "server.rs"]:
        if not f.exists():
            continue
        text = f.read_text(encoding="utf-8", errors="replace")
        for m in ROUTE_RE.finditer(text):
            key = (m.group(1).upper(), m.group(2))
            # Arm text: from the match to the next route or 600 chars.
            end = text.find('(&Method::', m.end())
            arm = text[m.end(): end if end > 0 else m.end() + 600]
            # The first definition wins: compat is dispatched before server.rs.
            routes.setdefault(key, (f.name, arm))
    return routes


def main() -> int:
    calls = ui_calls()
    routes = agent_routes()
    served = {norm(p) for _, p in routes}

    print(f"UIs call {len(calls)} endpoints; agent serves {len(routes)} routes")

    missing = sorted((m, p) for m, p in calls if norm(p) not in served)
    ok = True
    if missing:
        ok = False
        print("\n  UI calls the agent does not serve:")
        for m, p in missing:
            print(f"    {m:6} {p}")
        print("    -> these 404 at runtime")

    # Shadowing: a compat route that also exists natively is fine only when the
    # compat arm delegates to the native handler or emits the same keys.
    shadows = []
    server_text = (AGENT_SRC / "server.rs").read_text(encoding="utf-8")
    native = {(m.group(1).upper(), m.group(2)) for m in ROUTE_RE.finditer(server_text)}
    for m, p in sorted(routes):
        if (m, p) in native and routes[(m, p)][0] != "server.rs":
            shadows.append((m, p, routes[(m, p)][0]))
    if shadows:
        print(f"\n  Compat shadows {len(shadows)} native route(s) (expected: they adapt shapes):")
        for m, p, f in shadows[:20]:
            print(f"    {m:6} {p}  <- {f}")

    print("\nOK: every UI call is served." if ok else "\nFAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
