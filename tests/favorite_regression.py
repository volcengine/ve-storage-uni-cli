"""V2 Favorite CLI contracts through real binaries; isolated localhost fixtures only."""
import datetime
import http.server
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
from urllib.parse import parse_qs

from share_discovery_regression import Rpc, payload


FAVORITE_ITEM = {
    "InstanceId": "inst",
    "SpaceId": "space",
    "Path": "docs/report.pdf",
    "Name": "report.pdf",
    "Type": "file",
    "ContentType": "application/pdf",
    "UpdatedAt": "2026-12-08T12:00:00.000Z",
    "Size": 42,
    "ETag": '"etag-1"',
    "Starred": True,
    "FutureField": {"preserve": True},
}


class FavoriteService(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_arguments):
        pass

    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        self.server.events.append((self.path, dict(self.headers), raw))
        if self.path == "/v1/oauth/token":
            assert parse_qs(raw.decode())["grant_type"] == ["refresh_token"]
            body = {
                "access_token": "fixture-new-access",
                "refresh_token": "fixture-new-refresh",
                "expires_in": 3600,
                "token_type": "Bearer",
                "scope": "all",
                "instance_id": self.server.refresh_instance,
                "user_id": "fixture-user",
            }
            self._write_json(200, body)
            return

        assert self.path in ("/v2/favorite/add", "/v2/favorite/remove", "/v2/favorite/search"), self.path
        assert self.headers["Authorization"] in ("Bearer fixture-access", "Bearer fixture-new-access")
        assert not any(name.lower().startswith("x-tos-") for name in self.headers)

        if self.server.mode == "refresh" and self.headers["Authorization"] == "Bearer fixture-access":
            self._write_json(401, {"Error": {"Code": "Unauthorized", "Message": "expired"}, "RequestId": "fixture-request"})
            return

        if self.server.mode in ("403", "404", "503"):
            status = int(self.server.mode)
            code = {
                403: "Forbidden.FavoriteFeatureDisabled",
                404: "NotFound.Space",
                503: "ServiceUnavailable.FavoriteSearch",
            }[status]
            self._write_json(status, {"Error": {"Code": code, "Message": "fixture rejection"}, "RequestId": "fixture-request"})
            return

        if self.path in ("/v2/favorite/add", "/v2/favorite/remove"):
            if self.server.mode == "bad200":
                self._write_json(200, {})
                return
            self.send_response(204)
            self.send_header("Content-Length", "0")
            self.send_header("x-ids-request-id", "fixture-request")
            self.end_headers()
            return

        # /v2/favorite/search
        if self.server.mode == "empty":
            self._write_json(200, {"Items": [], "NextMarker": ""})
        elif self.server.mode == "short-page":
            self._write_json(200, {"Items": [], "NextMarker": "opaque-next-1"})
        elif self.server.mode == "malformed-missing-fields":
            self._write_json(200, {"Items": []})
        else:
            self._write_json(200, {"Items": [FAVORITE_ITEM], "NextMarker": "opaque-next-1"})

    def _write_json(self, status, body):
        encoded = json.dumps(body, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(encoded)))
        self.send_header("x-ids-request-id", "fixture-request")
        self.end_headers()
        self.wfile.write(encoded)


def seed(root, server, instance="inst"):
    origin = f"http://127.0.0.1:{server.server_port}"
    expiry = (datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(hours=1)).isoformat()
    (root / "config").write_text(
        f"[selected.adrive]\nauth_mode='oauth'\nendpoint='{origin}'\n"
        "region='cn-beijing'\nmax_retry_count=0\n"
    )
    (root / "credentials").write_text(
        "schema_version=1\n[selected.adrive.oauth]\n"
        "access_token='fixture-access'\nrefresh_token='fixture-refresh'\n"
        f"expires_at='{expiry}'\ninstance_id='{instance}'\nuser_id='fixture-user'\nauth_endpoint='{origin}'\n"
    )
    server.mode = "ok"
    server.refresh_instance = "inst"
    server.events.clear()


def invoke(binary, root, args, *, stdin=None):
    prefix = [] if binary.name == "ve-adrive-cli" else ["ve-adrive"]
    env = {key: value for key, value in os.environ.items() if not key.startswith(("ADRIVE_", "TOS_"))}
    result = subprocess.run(
        [
            str(binary),
            *prefix,
            "--config-path",
            str(root / "config"),
            "--credentials-path",
            str(root / "credentials"),
            "--profile",
            "selected",
            "--output",
            "json",
            *args,
        ],
        env=env,
        input=stdin,
        text=True,
        capture_output=True,
        timeout=30,
    )
    for secret in ("fixture-access", "fixture-new-access", "fixture-refresh", "fixture-new-refresh"):
        assert secret not in result.stdout + result.stderr, "token leaked"
    return result


def success_envelope(result):
    assert result.returncode == 0, result.stderr or result.stdout
    return json.loads(result.stdout)


def check_requests(binary, root, server):
    seed(root, server)

    # 1. Add file via URI
    env = success_envelope(invoke(binary, root, ["favorite", "add", "adrive://inst/space/docs/report.pdf"]))
    assert env["data"] == {
        "operation": "add",
        "instance_id": "inst",
        "space_id": "space",
        "path": "docs/report.pdf",
        "status": "succeeded",
        "request_id": "fixture-request",
    }
    assert "Starred" not in env["data"] and "starred" not in env["data"]
    assert server.events[-1][0] == "/v2/favorite/add"
    assert json.loads(server.events[-1][2]) == {"SpaceId": "space", "Path": "docs/report.pdf"}

    # 2. Remove folder via explicit --path preserving trailing '/'
    env = success_envelope(
        invoke(binary, root, ["favorite", "remove", "--instance", "inst", "--space", "space", "--path", "docs/sub/"])
    )
    assert env["data"]["operation"] == "remove" and env["data"]["path"] == "docs/sub/"
    assert server.events[-1][0] == "/v2/favorite/remove"
    assert json.loads(server.events[-1][2]) == {"SpaceId": "space", "Path": "docs/sub/"}

    # 3. Search with --name, --limit, --marker, and global --query JMESPath
    env = success_envelope(
        invoke(
            binary,
            root,
            ["favorite", "search", "adrive://inst/space/", "--name", " 报告 ", "--limit", "10", "--marker", "m-in"],
        )
    )
    assert env["data"]["items"] == [FAVORITE_ITEM]
    assert env["data"]["next_marker"] == "opaque-next-1"
    assert env["pagination"]["next_marker"] == "opaque-next-1"
    assert server.events[-1][0] == "/v2/favorite/search"
    assert json.loads(server.events[-1][2]) == {
        "SpaceId": "space",
        "Query": "报告",
        "Limit": 10,
        "Marker": "m-in",
    }

    # Global --query filters output without being sent to server
    res = invoke(binary, root, ["favorite", "search", "adrive://inst/space", "--query", "data.items[0].Path"])
    assert res.returncode == 0 and json.loads(res.stdout) == "docs/report.pdf", res.stdout
    assert json.loads(server.events[-1][2]) == {"SpaceId": "space"}

    # Short/empty page with next_marker preserved
    server.mode = "short-page"
    env = success_envelope(invoke(binary, root, ["favorite", "search", "adrive://inst/space"]))
    assert env["data"]["items"] == [] and env["data"]["next_marker"] == "opaque-next-1"
    assert env["pagination"]["next_marker"] == "opaque-next-1"

    # Retry policy: add/remove never retry on 503; search retries transient 503
    config = root / "config"
    config.write_text(config.read_text().replace("max_retry_count=0", "max_retry_count=2"))
    server.mode = "503"
    before = len(server.events)
    res = invoke(binary, root, ["favorite", "add", "adrive://inst/space/docs/report.pdf"])
    assert res.returncode != 0 and len(server.events) == before + 1

    before = len(server.events)
    res = invoke(binary, root, ["favorite", "remove", "adrive://inst/space/docs/report.pdf"])
    assert res.returncode != 0 and len(server.events) == before + 1

    before = len(server.events)
    res = invoke(binary, root, ["favorite", "search", "adrive://inst/space"])
    assert res.returncode != 0 and len(server.events) == before + 3

    # Exact 204 enforcement
    server.mode = "bad200"
    res = invoke(binary, root, ["favorite", "add", "adrive://inst/space/docs/report.pdf"])
    assert res.returncode != 0

    # Malformed 200 search response missing required NextMarker fails closed
    server.mode = "malformed-missing-fields"
    res = invoke(binary, root, ["favorite", "search", "adrive://inst/space"])
    assert res.returncode != 0

    # 403 / 404 map cleanly with request id
    for mode in ("403", "404"):
        server.mode = mode
        res = invoke(binary, root, ["favorite", "search", "adrive://inst/space"])
        assert res.returncode != 0 and "fixture-request" in res.stdout + res.stderr

    # 401 token refresh
    seed(root, server)
    server.mode = "refresh"
    env = success_envelope(invoke(binary, root, ["favorite", "search", "adrive://inst/space"]))
    assert [event[0] for event in server.events] == [
        "/v2/favorite/search",
        "/v1/oauth/token",
        "/v2/favorite/search",
    ]
    assert env["data"]["items"] == [FAVORITE_ITEM]


def check_offline_and_discovery(binary, root, server):
    seed(root, server)
    # Remove credentials to prove --describe and --dry-run are strictly offline
    (root / "credentials").unlink()

    # --describe
    group_env = success_envelope(invoke(binary, root, ["favorite", "--describe"]))
    assert group_env["data"]["command"] == "ve-adrive favorite"
    assert group_env["data"]["layer"] == "low-level"
    env = success_envelope(invoke(binary, root, ["favorite", "search", "--describe"]))
    assert env["data"]["command"] == "ve-adrive favorite search"
    assert env["data"]["layer"] == "low-level"
    assert env["data"]["authentication"] == "oauth"
    assert server.events == []

    # Capabilities layer & grouped help classify favorite as low-level
    low_caps = success_envelope(
        invoke(binary, root, ["capabilities", "--view", "compact", "--layer", "low_level"])
    )
    low_cmds = {row["command"] for row in low_caps["data"]["capabilities"]}
    for cmd in ("ve-adrive favorite add", "ve-adrive favorite remove", "ve-adrive favorite search"):
        assert cmd in low_cmds, low_cmds
    high_caps = success_envelope(
        invoke(binary, root, ["capabilities", "--view", "compact", "--layer", "high_level"])
    )
    high_cmds = {row["command"] for row in high_caps["data"]["capabilities"]}
    assert not any(cmd.startswith("ve-adrive favorite") for cmd in high_cmds), high_cmds
    low_groups = success_envelope(invoke(binary, root, ["capabilities", "--layer", "low_level"]))
    group_cmds = {cmd for group in low_groups["data"]["groups"] for cmd in group["commands"]}
    for cmd in ("ve-adrive favorite add", "ve-adrive favorite remove", "ve-adrive favorite search"):
        assert cmd in group_cmds, group_cmds
    low_group = next(g for g in low_groups["data"]["groups"] if g["layer"] == "low_level")
    assert low_group["command"] == "ve-adrive", low_group
    for keyword in ("File", "Chunk", "Favorite"):
        assert keyword in low_group["description"], low_group
    root_desc_en = success_envelope(invoke(binary, root, ["--describe"]))["data"]
    assert "Favorite" in root_desc_en["description"], root_desc_en
    root_low_en = next(g for g in root_desc_en["groups"] if g["name"] == "low_level")
    assert root_low_en["command"] == "ve-adrive", root_low_en
    for keyword in ("File", "Chunk", "Favorite"):
        assert keyword in root_low_en["description"], root_low_en
    root_desc_zh = success_envelope(invoke(binary, root, ["--describe", "--language", "zh"]))["data"]
    assert "收藏" in root_desc_zh["description"], root_desc_zh
    root_low_zh = next(g for g in root_desc_zh["groups"] if g["name"] == "low_level")
    assert root_low_zh["command"] == "ve-adrive", root_low_zh
    assert "收藏" in root_low_zh["description"], root_low_zh
    root_help = invoke(binary, root, ["--help"])
    assert root_help.returncode == 0, root_help.stderr
    high_sec, rest = root_help.stdout.split("Low-Level Commands:", 1)
    low_sec = rest.split("Capabilities / Utilities:", 1)[0]
    assert "  favorite " not in high_sec and "  favorite " in low_sec, root_help.stdout
    zh_help = invoke(binary, root, ["--help", "--language", "zh"])
    assert zh_help.returncode == 0, zh_help.stderr
    zh_high, zh_rest = zh_help.stdout.split("低阶命令:", 1)
    zh_low = zh_rest.split("能力 / 工具:", 1)[0]
    assert "  favorite " not in zh_high and "  favorite " in zh_low, zh_help.stdout
    principles = success_envelope(invoke(binary, root, ["doctor", "--check", "principles"]))
    assert principles["data"]["checks"][0]["status"] == "passed", principles
    assert server.events == []

    # --dry-run maps prod & BOE root hosts and issues 0 network requests
    env = success_envelope(
        invoke(
            binary,
            root,
            [
                "--endpoint",
                "https://idsapi-boe.volces.com",
                "favorite",
                "add",
                "adrive://inst/space/docs/",
                "--dry-run",
            ],
        )
    )
    plan = env["data"]
    assert plan["method"] == "POST" and plan["path"] == "/v2/favorite/add"
    assert plan["endpoint"] == "https://inst.idsapi-boe.volces.com"
    assert plan["body"] == {"SpaceId": "space", "Path": "docs/"}
    assert plan["network_requests"] == 0
    assert server.events == []

    # AK/SK auth mode is rejected offline
    res = invoke(
        binary,
        root,
        ["--auth-mode", "aksk", "favorite", "search", "adrive://inst/space", "--dry-run"],
    )
    assert res.returncode != 0 and server.events == []

    # IDS V2 forbidden path chars rejected offline in both explicit --path and encoded URI
    for bad_args in (
        ["favorite", "add", "--instance", "inst", "--space", "space", "--path", "docs/a:b.txt", "--dry-run"],
        ["favorite", "add", "adrive://inst/space/docs/a%3Ab.txt", "--dry-run"],
        ["favorite", "add", "adrive://inst/space/docs/a%3Fb.txt", "--dry-run"],
        ["favorite", "add", "adrive://inst/space/docs/a%2Ab.txt", "--dry-run"],
    ):
        res = invoke(binary, root, bad_args)
        assert res.returncode != 0 and server.events == [], (bad_args, res.stdout, res.stderr)

    # Search subfolder error must preserve InvalidParam code and full Space root message (no [/] truncation)
    bad_search = invoke(binary, root, ["favorite", "search", "adrive://inst/space/docs/", "--dry-run"])
    assert bad_search.returncode == 6 and server.events == [], (bad_search.stdout, bad_search.stderr)
    bad_search_env = json.loads(bad_search.stdout or bad_search.stderr)
    assert bad_search_env["ec"] == "InvalidParam", bad_search_env
    assert bad_search_env["error"]["code"] == "InvalidParam", bad_search_env
    assert "Space root" in bad_search_env["error"]["message"], bad_search_env

    # Trimmed --name length boundary: spaces + 100 CJK + spaces accepted; 101 CJK rejected
    padded_100 = f" {'中' * 100} "
    env_100 = success_envelope(
        invoke(binary, root, ["favorite", "search", "adrive://inst/space", "--name", padded_100, "--dry-run"])
    )
    assert env_100["data"]["body"]["Query"] == "中" * 100
    over_101 = invoke(binary, root, ["favorite", "search", "adrive://inst/space", "--name", "中" * 101, "--dry-run"])
    assert over_101.returncode == 6 and server.events == []

    # Skill export writes adrive-favorite domain (EN & ZH) aligned with help_scope and --auth-mode
    for language in ("en", "zh"):
        with tempfile.TemporaryDirectory() as export_dir:
            res = invoke(binary, root, ["skill", "export", "--dir", export_dir, "--language", language])
            assert res.returncode == 0, res.stderr or res.stdout
            exported = Path(export_dir)
            for skill_name in ("ve_adrive_favorite_add", "ve_adrive_favorite_remove", "ve_adrive_favorite_search"):
                skill_md = exported / "adrive-favorite" / skill_name / "SKILL.md"
                assert skill_md.exists(), f"missing {skill_md}"
                text = skill_md.read_text()
                assert "/v2/favorite/" in text and "file:preview" in text
                examples_heading = "## Examples" if language == "en" else "## 示例"
                param_table = text.split(examples_heading, 1)[0]
                assert "| `--auth-mode <AUTH_MODE>` | " in param_table, (language, skill_name, param_table)
                assert "| oauth /" in param_table, (language, skill_name, param_table)
                for hidden in ("| `--yes", "| `--confirm", "| `--quiet", "| `--verbose", "| `--no-color"):
                    assert hidden not in param_table, (language, skill_name, hidden, param_table)
    assert server.events == []

    # Help hides irrelevant confirmation/quiet/verbose flags, separates search Space root, and shows Examples
    for sub in ([], ["add"], ["remove"], ["search"]):
        res = invoke(binary, root, ["favorite", *sub, "--help"])
        assert res.returncode == 0, res.stderr
        for hidden in ("--yes", "--confirm", "--quiet", "--verbose"):
            assert hidden not in res.stdout, (sub, hidden, res.stdout)
        if sub:
            assert "Examples:" in res.stdout, (sub, res.stdout)
        if sub == ["search"]:
            assert "Space root" in res.stdout and "--marker" in res.stdout, res.stdout

    # MCP discovery, describe, planning, XOR rejection, and live execution
    seed(root, server)
    rpc = Rpc(binary, root)
    try:
        tools = {tool["name"]: tool for tool in rpc.call(2, "tools/list", {})["tools"]}
        for name in ("ve_adrive_favorite_add", "ve_adrive_favorite_remove", "ve_adrive_favorite_search"):
            assert name in tools, name
            props = tools[name]["inputSchema"]["properties"]
            assert "yes" not in props and "confirm" not in props and "quiet" not in props
            assert props["auth_mode"]["enum"] == ["oauth"], (name, props["auth_mode"])
            desc = tools[name]["description"]
            assert "oauth" in desc.lower() and "file:preview" in desc, (name, desc)
        assert "next_marker" in tools["ve_adrive_favorite_search"]["description"]
        assert "maxLength" not in tools["ve_adrive_favorite_search"]["inputSchema"]["properties"]["name"]
        assert tools["ve_adrive_favorite_add"]["annotations"]["readOnlyHint"] is False
        assert tools["ve_adrive_favorite_remove"]["annotations"]["readOnlyHint"] is False
        assert tools["ve_adrive_favorite_search"]["annotations"]["readOnlyHint"] is True
        described = payload(
            rpc.call(
                99,
                "tools/call",
                {"name": "ve_adrive_favorite_search", "arguments": {"describe": True, "execute": True}},
            )
        )
        assert described["exit_code"] == 0 and json.loads(described["stdout"])["data"]["layer"] == "low-level"
        assert server.events == []

        planned = payload(
            rpc.call(
                3,
                "tools/call",
                {
                    "name": "ve_adrive_favorite_add",
                    "arguments": {"target": "adrive://inst/space/docs/report.pdf", "profile": "selected"},
                },
            )
        )
        assert planned["execution_status"] == "planned_not_executed" and server.events == []

        for req_id, tool_name, bad_args in (
            (10, "ve_adrive_favorite_add", {"target": "adrive://inst/space/docs/", "space": "space"}),
            (11, "ve_adrive_favorite_add", {"target": "adrive://inst/space/"}),
            (12, "ve_adrive_favorite_search", {"target": "adrive://inst/space/docs/"}),
            (13, "ve_adrive_favorite_search", {"target": "adrive://inst/space", "auth_mode": "aksk"}),
            (14, "ve_adrive_favorite_search", {"target": "adrive://inst/space", "name": "中" * 101}),
        ):
            bad = rpc.call(req_id, "tools/call", {"name": tool_name, "arguments": bad_args})
            assert bad.get("isError") is True, (tool_name, bad_args, bad)

        planned_padded = payload(
            rpc.call(
                15,
                "tools/call",
                {
                    "name": "ve_adrive_favorite_search",
                    "arguments": {
                        "target": "adrive://inst/space",
                        "auth_mode": "oauth",
                        "name": f" {'中' * 100} ",
                    },
                },
            )
        )
        assert planned_padded["execution_status"] == "planned_not_executed" and server.events == []

        exec_resp = payload(
            rpc.call(
                4,
                "tools/call",
                {
                    "name": "ve_adrive_favorite_search",
                    "arguments": {
                        "target": "adrive://inst/space",
                        "name": "report",
                        "limit": 10,
                        "profile": "selected",
                        "execute": True,
                    },
                },
            )
        )
        assert exec_resp["exit_code"] == 0
        assert json.loads(exec_resp["stdout"])["data"]["items"] == [FAVORITE_ITEM]
        assert len(server.events) == 1 and server.events[0][0] == "/v2/favorite/search"
    finally:
        rpc.close()


def main(binaries):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), FavoriteService)
    server.events = []
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        for raw in binaries:
            binary = Path(raw).resolve()
            with tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                check_requests(binary, root, server)
                check_offline_and_discovery(binary, root, server)
    finally:
        server.shutdown()
    print("favorite_regression: PASSED")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("usage: favorite_regression.py <binary> [<binary>...]")
    main(sys.argv[1:])
