"""Run against a fresh, disposable database only. Uses the compiled binary."""

import json
import os
import pathlib
import socket
import subprocess
import tempfile
import urllib.error
import urllib.request

binary = pathlib.Path(
    os.environ.get("AB_TEST_BIN", "target/debug/aster_blog")
).resolve()
password = "a-test-password-here"
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    addr = f"127.0.0.1:{sock.getsockname()[1]}"
env = {k: v for k, v in os.environ.items() if not k.startswith("AB_")}
env["AB_BIND"] = addr
if os.getenv("AB_TEST_DATABASE_URL"):
    env["AB_DATABASE_URL"] = os.environ["AB_TEST_DATABASE_URL"]


def call(path, body=None, cookie="", expected=200, csrf=True):
    headers = {
        "Cookie": cookie,
        "Content-Type": "application/json",
        "X-Real-IP": "198.51.100.1",
    }
    if csrf:
        headers["X-Aster"] = "1"
    req = urllib.request.Request(
        "http://" + addr + path,
        None if body is None else json.dumps(body).encode(),
        headers,
    )
    try:
        res = urllib.request.urlopen(req, timeout=25)
    except urllib.error.HTTPError as err:
        res = err
    with res:
        payload = res.read().decode()
        assert res.status == expected, (path, res.status, payload[:300])
        if "Set-Cookie" in res.headers:
            return res.headers["Set-Cookie"].split(";")[0]
        return (
            json.loads(payload)
            if res.headers.get_content_type() == "application/json"
            else payload
        )


def run(cwd, first):
    p = subprocess.Popen([binary], cwd=cwd, env=env, stdout=subprocess.PIPE, text=True)
    try:
        code = None
        for line in p.stdout:
            if "一次性安装码" in line:
                code = line.split()[-1]
            if "listening" in line:
                break
        else:
            raise AssertionError("server failed to start")
        if first:
            call("/api/setup", {"action": "verify", "code": "wrong"}, expected=422)
            call("/api/setup", {"action": "finish", "code": code}, expected=403)
            call(
                "/api/setup",
                {"action": "verify", "code": code},
                expected=403,
                csrf=False,
            )
            ticket = call("/api/setup", {"action": "verify", "code": code})["ticket"]
            call("/api/setup", {"action": "verify", "code": code}, expected=422)
            call(
                "/api/setup",
                {"action": "database", "code": ticket, "database": "sqlite"},
            )
            finish = {
                "action": "finish",
                "code": ticket,
                "name": "owner",
                "title": "Test & Blog",
                "password": password,
                "registration": True,
            }
            call("/api/setup", finish)
            call("/api/setup", finish, expected=404)
        else:
            assert code is None
        call("/setup", expected=404)
        call("/api/setup", {}, expected=404)
        call("/api/setup", {}, expected=404, csrf=False)
        assert "Test &amp; Blog" in call("/")
        admin = call("/api/login", {"name": "owner", "password": password})
        if not first:
            assert len(call("/api/posts", cookie=admin)) == 1
            assert call("/api/me", cookie=admin)["nickname"] == "同名作者"
            return
        call("/api/registration", False, admin)
        credentials = {"name": "alice", "password": password}
        call("/api/register", credentials, expected=403)
        call("/api/registration", True, admin)
        visitor = call("/api/register", credentials)
        call("/api/posts", cookie=visitor, expected=403)
        call("/api/moderation", cookie=visitor, expected=403)

        profile = call("/api/me", cookie=visitor)
        uid = profile["id"]
        assert uid != "alice" and profile["nickname"] == profile["username"] == "alice"
        call("/api/profile/nickname", "   ", visitor, 422)
        call("/api/profile/nickname", "字" * 65, visitor, 422)
        updated = call("/api/profile/nickname", "  同名作者  ", visitor)
        assert updated["id"] == uid and updated["nickname"] == "同名作者"
        call("/api/profile/nickname", "同名作者", admin)
        assert "同名作者" in call("/")
        assert (
            sum(u["nickname"] == "同名作者" for u in call("/api/users", cookie=admin))
            == 2
        )

        def role(value):
            call("/api/users", {"id": uid, "role": value, "disabled": False}, admin)
            return call("/api/login", credentials)

        author = role("author")
        call("/api/me", cookie=visitor, expected=401)
        other = call("/api/posts", cookie=admin)[0]
        call("/api/posts/" + other["id"], cookie=author, expected=403)
        call(
            "/api/posts",
            {
                "id": other["id"],
                "generation": other["generation"],
                "action": "block",
                "reason": "test",
            },
            admin,
            403,
        )
        draft = {"title": "Hello <script>", "content": "**secret**", "action": "save"}
        key = call("/api/posts", draft, author)
        url = "/posts/" + key + "/"

        def mutate(action, actor=None, expected=200, **data):
            row = call("/api/posts/" + key, cookie=admin)["post"]
            return call(
                "/api/posts",
                dict(action=action, id=key, generation=row["generation"], **data),
                author if actor is None else actor,
                expected,
            )

        call(url, expected=404)
        mutate("publish", title=draft["title"], content="**hello**")
        assert "<strong>hello</strong>" in call(url)
        call(
            "/api/posts",
            {"id": key, "action": "withdraw", "generation": 1},
            author,
            409,
        )
        mutate("save", expected=403, title="no", content="no")
        mutate("publish", title="New", content="second")
        assert "second" in call(url)
        assert len(call("/api/posts/" + key, cookie=author)["versions"]) == 3
        comments = "/api/comments/" + key
        call(
            comments,
            {
                "message": "wait",
                "anonymous": True,
                "nickname": "owner",
                "website": "javascript:foo",
            },
            expected=422,
        )
        assert (
            call(comments, {"message": "wait", "anonymous": True, "nickname": "owner"})
            == "pending"
        )
        assert call(comments) == []
        entry = call("/api/moderation", cookie=author)[0]
        assert entry["ip"] == "127.0.0.1"
        review_avatar = "/api/moderation/" + entry["id"] + "/avatar"
        public_avatar = "/api/avatar/" + entry["id"]
        call(public_avatar, expected=404)
        call(review_avatar, expected=401)
        assert "<svg" in call(review_avatar, cookie=author)
        assert "<svg" in call(review_avatar, cookie=admin)
        assert call(comments, {"message": "ok"}, author) == "public"
        review = {"id": entry["id"], "from": "pending", "to": "public"}
        call("/api/moderation", review, author)
        call("/api/moderation", review, admin, 409)
        assert "<svg" in call(public_avatar)
        public = call(comments)
        assert len(public) == 2 and all(
            "ip" not in c and "avatar" not in c for c in public
        )
        assert all("account" not in c and "username" not in c for c in public)
        assert "同名作者" in call(url) and "alice" not in call(url)
        call("/api/profile/nickname", "小星 <AB>", author)
        assert "小星 &lt;AB&gt;" in call(url) and "小星 &lt;AB&gt;" in call("/")
        assert "alice" not in call("/") and "alice" not in call(url)
        assert [(c["nickname"], c["logged_in"]) for c in call(comments)] == [
            ("owner", False),
            ("小星 <AB>", True),
        ]
        changed = call("/api/posts/" + key, cookie=author)
        assert changed["post"]["author_id"] == uid
        assert all(v["saved_by"] == "小星 <AB>" for v in changed["versions"])
        assert any(
            c["acted_by"] == "小星 <AB>" for c in call("/api/moderation", cookie=admin)
        )
        limited = role("visitor")
        call("/api/moderation", cookie=author, expected=401)
        call("/api/moderation", cookie=limited, expected=403)
        call(review_avatar, cookie=limited, expected=403)
        call("/api/posts/" + key, cookie=limited, expected=403)
        author = role("author")
        call("/api/posts/" + key, cookie=author)
        mutate("withdraw", admin, 403)
        mutate("block", author, 403, reason="test")
        assert "second" in call(url)
        mutate("block", admin, reason="test")
        assert call(comments) == []
        call(public_avatar, expected=404)
        assert "<svg" in call(review_avatar, cookie=admin)
        call(url, expected=404)
        mutate("trash", author)
        mutate("restore", author)
        mutate("publish", author, 403, title="x", content="y")
        mutate("publish_draft", author, 403)
        mutate("publish_draft", admin, 403)
        mutate("unblock", admin)
        mutate("publish", author, title="back", content="again")
        mutate("withdraw", author)
        call(url, expected=404)
        previous = call("/api/posts/" + key, cookie=author)["post"]
        mutate("save", title="Empty", content="  ")
        mutate("publish_draft", author, 422)
        mutate("save", title="Latest", content="**latest saved text**")
        call(
            "/api/posts",
            {
                "action": "publish_draft",
                "id": key,
                "generation": previous["generation"],
            },
            author,
            409,
        )
        call(url, expected=404)
        saved = call("/api/posts/" + key, cookie=author)
        mutate("publish_draft", author)
        published = call("/api/posts/" + key, cookie=author)
        assert published["post"]["published"] == saved["post"]["head"]
        assert published["versions"] == saved["versions"]
        assert "<strong>latest saved text</strong>" in call(url)
        mutate("publish_draft", author, 403)
        mutate("trash", author)
        mutate("publish_draft", admin, 409)
        mutate("purge", author)
        assert not call("/api/moderation", cookie=admin)
        call("/api/users", {"id": uid, "role": "author", "disabled": True}, admin)
        call("/api/me", cookie=author, expected=401)
        call("/api/login", credentials, expected=401)
        call("/api/logout", {}, admin)
        call("/api/me", cookie=admin, expected=401)
    finally:
        p.terminate()
        p.wait(timeout=5)


with tempfile.TemporaryDirectory() as tmp:
    run(tmp, True)
    run(tmp, False)
    subprocess.run([binary, "export", "public"], cwd=tmp, env=env, check=True)
    assert "你好，世界" in pathlib.Path(tmp, "public/index.html").read_text()
    assert "同名作者" in pathlib.Path(tmp, "public/index.html").read_text()
    if "AB_DATABASE_URL" not in env:
        pathlib.Path(tmp, "data/aster.sqlite").rename(pathlib.Path(tmp, "backup"))
        assert (
            subprocess.run(
                [binary], cwd=tmp, env=env, timeout=10, check=False, capture_output=True
            ).returncode
            != 0
        )
    print("Lifecycle OK")
