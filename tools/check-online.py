"""Run only against a disposable test database. Creates two player accounts and characters."""
import os
import secrets
from playwright.sync_api import sync_playwright, expect

url = os.environ.get("TEST_ORIGIN", "http://127.0.0.1:8080")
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
    page.goto(url + "/online.html")
    fill(page, "#login", username, password)
    expect(page.locator("#pick")).to_be_visible()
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
        ws.onopen = () => ws.send(JSON.stringify({kind:'Join', version:1, ticket}));
        ws.onmessage = ({data}) => {
            clearTimeout(timeout);
            const reply = JSON.parse(data);
            ws.close();
            resolve(reply.code || reply.kind);
        };
        ws.onerror = () => reject(Error('socket failed'));
    })""", ticket)


def wait_for_release(page):
    page.wait_for_function("""async () => !(await (await fetch('/api/characters')).json())[0].online""",
                           polling=100, timeout=7000)


def enter(page):
    page.locator("#roles button").first.click()


def world(page, ticket):
    page.evaluate("""ticket => {
        const ws = window.session = new WebSocket(location.origin.replace(/^http/, 'ws') + '/ws');
        window.state = null;
        window.closedWorld = false;
        window.seq = 0;
        ws.onopen = () => ws.send(JSON.stringify({kind:'Join', version:1, ticket}));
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
        window.move = x => ws.send(JSON.stringify({kind:'Intent', version:1, epoch,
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
    peer.goto(url + "/online.html")
    api(peer, "register", friend, csrf=False, status=403)
    api(peer, "register", {**friend, "is_admin": True}, status=422)
    api(peer, "register", {**friend, "password": "short"}, status=400)
    peer.locator("#signup").click()
    form = peer.locator("#register")
    form.locator("[name=username]").fill(friend["username"])
    form.locator("[name=password]").fill(friend["password"])
    form.locator("[name=repeat]").fill("mismatch")
    form.locator(".primary").click()
    expect(peer.locator("#notice")).to_contain_text("两次密码不一致")
    form.locator("[name=repeat]").fill(friend["password"])
    form.locator(".primary").click()
    expect(peer.locator("#roles .empty")).to_have_count(3)
    api(peer, "register", friend, status=409)
    api(peer, "admin/overview", status=401)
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
    peer.wait_for_function("id => !state.peers.some(p => String(p[0]) === id)", arg=char)
    peer.close()
    wait_for_release(replacement)
    world(owner, admission(owner, char))
    assert owner.evaluate("state.hero.center[0]") > x
    assert owner.evaluate("state.profile.bag.gold + state.profile.progress.xp") == 0
    assert owner.evaluate("state.profile.bag.auto") == 30
    assert owner.evaluate("state.community.roster.guild") == guild
    owner.wait_for_function("state.community.roster.contacts[0][1] === '离线'")
    owner.evaluate("session.close()")
    wait_for_release(owner)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.getenv("CHROMIUM"))
    errors = []
    admin = browser.new_page()
    admin.on("pageerror", lambda e: errors.append(str(e)))
    admin.goto(url + "/admin")
    fill(admin, "#login", os.environ["TEST_ADMIN"], os.environ["TEST_PASSWORD"])
    admin.locator("#add").click()
    fill(admin, "#edit", username, password)
    row = admin.locator("tbody tr").filter(has_text=username)
    expect(row).to_be_visible()
    first = player()
    api(first, "admin/overview", status=401)
    api(first, "characters", {"slot": 1, "name": role}, csrf=False, status=403)
    api(first, "characters", {"slot": 1, "name": role, "gold": 10000}, status=422)
    first.locator("#roles .empty").first.click()
    first.locator("#new input").fill(role)
    first.locator("#new .primary").click()
    expect(first.locator("#roles")).to_contain_text("Lv.1")
    actor = api(first, "characters")[0]
    assert (actor["level"], actor["xp"], actor["gold"]) == (1, "0", "0")
    api(first, "characters", {"slot": 1, "name": "占位"}, status=409)
    api(first, "characters", {"slot": 2, "name": role.upper()}, status=409)
    api(first, "characters", {"slot": 4, "name": role}, status=400)
    char = actor["id"]
    ticket = admission(first, char)
    stale = admission(first, char)
    assert join(admin, ticket) == "Expired"  # Another cookie cannot consume this ticket.
    assert join(first, ticket) == "Welcome"
    assert join(first, ticket) == "Expired"
    assert join(first, stale) == "Expired"
    wait_for_release(first)
    enter(first)
    expect(first.locator("#profile")).to_be_visible()
    expect(first.locator("#status")).to_have_text("角色已连接")
    expect(first.locator("#latency")).to_contain_text("ms")
    expect(first.locator("#identity")).to_have_text(role)
    expect(first.locator("#gold")).to_have_text("0")
    assert first.locator("canvas, #court").count() == 0
    second = player()
    enter(second)
    second.locator("dialog").get_by_text("取消", exact=True).click()
    expect(first.locator("#profile")).to_be_visible()
    enter(second)
    second.get_by_text("确认接管", exact=True).click()
    expect(second.locator("#profile")).to_be_visible()
    expect(first.locator("#profile")).to_be_hidden()
    expect(second.locator("#status")).to_have_text("角色已连接")
    assert api(second, "characters")[0]["revision"] == actor["revision"]
    second.reload()
    expect(second.locator("#roles")).to_contain_text(role)
    wait_for_release(second)
    enter(second)
    expect(second.locator("#profile")).to_be_visible()
    expect(second.locator("#status")).to_have_text("角色已连接")
    assert api(second, "characters")[0]["revision"] == actor["revision"]
    admin.locator("#refresh").click()
    expect(row).to_contain_text("在线")
    if os.getenv("ADMIN_SCREEN"):
        admin.screenshot(path=os.environ["ADMIN_SCREEN"])
    row.get_by_text("停用", exact=True).click()
    admin.locator("#submit").click()
    expect(row).to_contain_text("已停用")
    expect(second.locator("#profile")).to_be_hidden()
    api(second, "characters", status=401)
    row.get_by_text("恢复", exact=True).click()
    admin.locator("#submit").click()
    expect(row).to_contain_text("已启用")
    api(first, "me", status=401)
    third = player()
    expect(third.locator("#roles")).to_contain_text(role)
    replacement = player()
    check_world(third, replacement, char)
    replacement.close()
    third.locator("#logout").click()
    expect(third.locator("#login")).to_be_visible()
    api(third, "me", status=401)
    admin.get_by_text("操作记录", exact=True).click()
    expect(admin.locator("tbody")).to_contain_text("停用账号")
    assert not errors, errors
    print("PASS: operator, signup, sessions, character creation, profile, takeover, refresh, revocation, peers, friends, guild permissions and chat, movement and persisted re-entry")
    browser.close()
