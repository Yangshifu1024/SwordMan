"""Run only against a disposable test database. Creates two player accounts and characters."""
import os
import secrets
import time
from urllib.parse import quote
from playwright.sync_api import sync_playwright, expect

url = os.environ.get("TEST_ORIGIN", "http://127.0.0.1:8080")
admin_path = "/" + (os.environ.get("ADMIN_PATH", "/admin").strip().strip("/") or "admin")
admin_api = admin_path.lstrip("/")
username = "test_" + secrets.token_hex(4)
password = secrets.token_urlsafe(20)
role = secrets.token_hex(4)


def fill(page, selector, user, secret):
    form = page.locator(selector)
    form.locator('[name=username]').fill(user)
    form.locator('[name=password]').fill(secret)
    if selector == "#login" and form.locator(".primary").count():
        form.locator(".primary").click()
    else:
        form.locator("button").last.click()


def player():
    page = browser.new_page()
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(url + "/healthz")
    api(page, "login", {"username": username, "password": password})
    return page


def api(page, route, body=None, *, csrf=True, status=200):
    # Use the browser cookie jar, including Secure cookies on the loopback origin.
    result, data = page.evaluate("""async ([route, body, csrf]) => {
        const headers = {'content-type': 'application/json'};
        if (csrf) headers['x-swordman'] = '1';
        const r = await fetch('/api/' + route, body ? {
            method:'POST', headers, body:JSON.stringify(body)
        } : {});
        return [r.status, await r.json().catch(() => null)];
    }""", [route, body, csrf])
    assert result == status, (route, result, status)
    return data


def admission(page, character):
    return api(page, "play", {"id": character})["ticket"]


def join(page, ticket):
    return page.evaluate("""ticket => new Promise((resolve, reject) => {
        const ws = new WebSocket(location.origin.replace(/^http/, 'ws') + '/ws');
        const timeout = setTimeout(() => reject(Error('join timed out')), 6000);
        ws.onopen = () => ws.send(JSON.stringify({kind:'Join', version:3, ticket}));
        ws.onmessage = ({data}) => {
            clearTimeout(timeout);
            const reply = JSON.parse(data);
            ws.close();
            resolve(reply.code || reply.kind);
        };
        ws.onerror = () => reject(Error('socket failed'));
    })""", ticket)


def wait_for_release(page):
    deadline = time.monotonic() + 7.0
    while any(row["online"] for row in api(page, "characters")):
        assert time.monotonic() < deadline, "character lease was not released in time"
        time.sleep(0.05)



def world(page, ticket):
    page.evaluate("""ticket => {
        const ws = window.session = new WebSocket(location.origin.replace(/^http/, 'ws') + '/ws');
        window.state = null;
        window.closedWorld = false;
        window.seq = 0;
        ws.onopen = () => ws.send(JSON.stringify({kind:'Join', version:3, ticket}));
        ws.onclose = () => window.closedWorld = true;
        ws.onmessage = ({data}) => {
            const msg = JSON.parse(data);
            if (msg.kind === 'Welcome') {
                window.epoch = msg.epoch;
                ws.send(JSON.stringify({kind:'Enter'}));
            } else if (msg.kind === 'Frame') {
                const [profile, visit, hero, log, peers, , community] = JSON.parse(msg.data);
                window.state = {profile, visit, hero, log, peers, community, ack:msg.ack};
            }
        };
        window.move = x => ws.send(JSON.stringify({kind:'Intent', version:2, epoch,
            sequence:++seq, axis:[x,0], pressed:0, held:0, jump:false, medicine:false}));
    }""", ticket)
    page.wait_for_function("state !== null", timeout=15000)


def social(page, action):
    # Leave enough simulation time between directory writes for the rate limit.
    page.wait_for_timeout(400)
    page.evaluate("""action => session.send(JSON.stringify({
        kind:'Operation', epoch, sequence:++seq,
        data:JSON.stringify({Social:action})
    }))""", action)
    page.wait_for_function("state.ack === seq")


def check_community(owner, peer):
    name = peer.evaluate("state.profile.name")
    guild = secrets.token_hex(4)
    social(owner, {"Directory": ["Request", name]})
    peer.wait_for_function("state.community.roster?.contacts[0]?.[1] === '待确认'")
    social(peer, {"Directory": ["Accept", role]})
    owner.wait_for_function("state.community.roster?.contacts[0]?.[1] === '在线'")
    social(owner, {"Directory": ["Found", guild]})
    social(peer, {"Directory": ["Apply", guild]})
    social(owner, {"Directory": ["Approve", name]})
    peer.wait_for_function("state.community.roster.members.length === 2")
    social(peer, {"Directory": ["Notice", "无权发公告"]})
    assert not peer.evaluate("state.community.roster.notice")
    social(owner, {"Directory": ["Promote", name]})
    social(peer, {"Directory": ["Notice", "风雷原见"]})
    owner.wait_for_function("state.community.roster.notice === '风雷原见'")
    social(owner, {"Say": ["Guild", "集合"]})
    peer.wait_for_function("state.community.messages.some(line => line.includes('集合'))")
    return guild


def check_world(owner, replacement, char):
    # Two separate accounts. Neither client sends coordinates or character stats.
    friend = {"username": "peer_" + secrets.token_hex(4), "password": secrets.token_urlsafe(20)}
    peer = browser.new_page()
    peer.goto(url + "/healthz")
    api(peer, "register", friend, csrf=False, status=403)
    api(peer, "register", {**friend, "is_admin": True}, status=422)
    api(peer, "register", {**friend, "password": "short"}, status=400)
    api(peer, "register", friend)
    api(peer, "register", friend, status=409)
    api(peer, f"{admin_api}/overview", status=401)
    api(peer, f"{admin_api}/performance", status=401)
    api(peer, "characters", {"slot": 1, "name": secrets.token_hex(4)})
    other = api(peer, "characters")[0]["id"]
    world(owner, admission(owner, char))
    world(peer, admission(peer, other))
    owner.wait_for_function("id => state.peers.some(p => String(p[0]) === id)", arg=other)
    assert owner.evaluate("state.visit.scene") == "Town"
    x = owner.evaluate("state.hero.center[0]")
    owner.evaluate("move(1)")
    owner.wait_for_function("x => state.hero.center[0] > x", arg=x)
    owner.evaluate("move(0)")
    owner.wait_for_function("state.ack === 2")
    peer.wait_for_function("""([id,x]) => state.peers.some(p =>
        String(p[0]) === id && p[2].center[0] > x)""", arg=[char, x])

    samples = api(admin, f"{admin_api}/performance")
    assert any(row["name"] == "整区单步 μs" and row["n"] > 0 for row in samples)
    assert all(row["p50"] <= row["p95"] <= row["p99"] for row in samples)
    guild = check_community(owner, peer)
    confirm = api(replacement, "play", {"id": char})["confirm"]
    world(replacement, api(replacement, "play", {"id": char, "confirm": confirm})["ticket"])
    owner.wait_for_function("closedWorld")
    assert replacement.evaluate("state.hero.center[0]") > x
    replacement.evaluate("""session.send(JSON.stringify({kind:'Operation', epoch, sequence:++seq,
        data:JSON.stringify({gold:999999, xp:999999})}))""")
    replacement.wait_for_function("state.ack === 1")
    assert replacement.evaluate("state.profile.bag.gold + state.profile.progress.xp") == 0
    replacement.evaluate("""() => {
        const {filter, locked, quick} = state.profile.bag;
        session.send(JSON.stringify({kind:'Operation', epoch, sequence:++seq,
            data:JSON.stringify({Options:{filter, locked, quick, auto:30, sort:true}})}));
    }""")
    replacement.wait_for_function("state.ack === 2 && state.profile.bag.auto === 30")
    replacement.evaluate("session.close()")
    replacement.wait_for_function("closedWorld")
    peer.wait_for_function("id => !state.peers.some(p => String(p[0]) === id)", arg=char)
    peer.close()
    wait_for_release(replacement)
    world(owner, admission(owner, char))
    assert owner.evaluate("state.hero.center[0]") > x
    assert owner.evaluate("state.profile.bag.gold + state.profile.progress.xp") == 0
    assert owner.evaluate("state.profile.bag.auto") == 30
    assert owner.evaluate("state.community.roster.guild") == guild
    owner.wait_for_function("state.community.roster.contacts[0][1] === '离线'")
    # Disconnect before the next periodic movement checkpoint.
    final_x = owner.evaluate("state.hero.center[0]")
    owner.evaluate("move(1)")
    owner.wait_for_function("x => state.hero.center[0] > x + 0.1", arg=final_x)
    owner.evaluate("session.close()")
    owner.wait_for_function("closedWorld")
    wait_for_release(owner)
    world(owner, admission(owner, char))
    assert owner.evaluate("state.hero.center[0]") > final_x
    owner.evaluate("session.close()")
    owner.wait_for_function("closedWorld")
    wait_for_release(owner)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.getenv("CHROMIUM"))
    errors = []
    admin = browser.new_page()
    admin.on("pageerror", lambda e: errors.append(str(e)))
    admin.goto(url + admin_path)
    fill(admin, "#login", os.environ["TEST_ADMIN"], os.environ["TEST_PASSWORD"])
    admin.locator("#add").click()
    fill(admin, "#edit", username, password)
    row = admin.locator("tbody tr").filter(has_text=username)
    expect(row).to_be_visible()
    first = player()
    api(first, f"{admin_api}/overview", status=401)
    api(first, "characters", {"slot": 1, "name": role}, csrf=False, status=403)
    api(first, "characters", {"slot": 1, "name": role, "gold": 10000}, status=422)
    api(first, "characters", {"slot": 1, "name": role})
    actor = api(first, "characters")[0]
    assert (actor["level"], actor["xp"], actor["gold"]) == (1, "0", "0")
    api(first, "characters", {"slot": 1, "name": "占位"}, status=409)
    api(first, "characters", {"slot": 2, "name": role.upper()}, status=409)
    api(first, "characters", {"slot": 7, "name": role}, status=400)
    api(first, "characters", {"slot": 2, "name": role, "school": "Unknown"}, status=400)
    schools = ["Swordsman", "Archer"] * 3
    chinese_name = "侠" + secrets.token_hex(3)
    for slot, school in enumerate(schools[1:], start=2):
        name = chinese_name if slot == 2 else secrets.token_hex(4)
        api(first, "characters", {"slot": slot, "name": name, "school": school})
    roster = api(first, "characters")
    assert [(c["slot"], c["school"]) for c in roster] == list(enumerate(schools, start=1))
    # 账号与角色由服务端按页筛选。筛选后，超出范围的页码回到末页。
    accounts = api(admin, f"{admin_api}/overview?tab=0&q={username}&filter=1&page=999")
    assert accounts["page"] == 0 and accounts["total"] == 1 and "roles" not in accounts
    assert accounts["players"][0]["roles"] == 6
    roles = api(admin, f"{admin_api}/overview?tab=1&q={username}&filter=2")
    assert roles["total"] == len(roles["roles"]) == 6 and "players" not in roles
    found = api(admin, f"{admin_api}/overview?tab=1&q={quote(chinese_name)}")
    assert found["total"] == 1 and found["roles"][0]["name"] == chinese_name
    assert api(admin, f"{admin_api}/overview?tab=1&q={username}&filter=1")["total"] == 0
    api(admin, f"{admin_api}/overview?tab=5", status=400)
    char = actor["id"]
    ticket = admission(first, char)
    stale = admission(first, char)
    assert join(admin, ticket) == "Expired"  # Another cookie cannot consume this ticket.
    assert join(first, ticket) == "Welcome"
    assert join(first, ticket) == "Expired"
    assert join(first, stale) == "Expired"
    wait_for_release(first)
    world(first, admission(first, char))
    second = player()
    confirm = api(second, "play", {"id": char})["confirm"]
    world(second, api(second, "play", {"id": char,"confirm": confirm})["ticket"])
    first.wait_for_function("closedWorld")
    admin.locator("#refresh").click()
    expect(row).to_contain_text("在线")
    if os.getenv("ADMIN_SCREEN"):
        admin.screenshot(path=os.environ["ADMIN_SCREEN"])
    row.get_by_text("停用", exact=True).click()
    admin.locator("#submit").click()
    expect(row).to_contain_text("已停用")
    second.wait_for_function("closedWorld")
    api(second, "characters", status=401)
    row.get_by_text("恢复", exact=True).click()
    admin.locator("#submit").click()
    expect(row).to_contain_text("已启用")
    api(first, "me", status=401)
    third = player()
    replacement = player()
    check_world(third, replacement, char)
    replacement.close()
    api(third, "logout", {})
    api(third, "me", status=401)
    admin.get_by_text("操作记录", exact=True).click()
    expect(admin.locator("tbody")).to_contain_text("停用账号")
    admin.get_by_text("经济流水", exact=True).click()
    expect(admin.locator("thead")).to_contain_text("变动明细")
    admin.locator("nav").get_by_text("性能监控", exact=True).click()
    expect(admin.locator("thead")).to_contain_text("P99")
    assert not errors, errors
    print("PASS: operator, signup, sessions, character creation, profile, takeover, refresh, revocation, peers, friends, guild permissions and chat, movement and persisted re-entry")
    browser.close()
