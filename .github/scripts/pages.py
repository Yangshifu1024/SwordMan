"""Assemble the tagged SwordMan website and check the published release."""
import argparse
import hashlib
import json
from html.parser import HTMLParser
from pathlib import Path
import re
import shutil
import subprocess
import tomllib
from urllib.parse import unquote, urlsplit


REPOSITORY = "Yangshifu1024/SwordMan"
HOME = "https://swordman.io/"
GITHUB = f"https://github.com/{REPOSITORY}"
VERSION = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
PACKAGES = ("windows-x86_64-setup.exe", "macos-arm64.dmg", "linux-x86_64.AppImage")


def version(tag):
    match = VERSION.fullmatch(tag)
    if not match:
        raise ValueError(f"Expected a stable vX.Y.Z tag, got {tag!r}")
    return tuple(map(int, match.groups()))


def downloads(tag):
    return {f"{GITHUB}/releases/download/{tag}/SwordMan-{tag}-{suffix}" for suffix in PACKAGES}


def check_release(tag, latest, published):
    number = version(tag)
    if latest["draft"] or latest["prerelease"] or latest["tag_name"] != tag:
        raise ValueError(f"{tag} is not the latest stable release")
    # GitHub lets maintainers mark an older release as latest.
    if any(version(t) > number for t in published if VERSION.fullmatch(t)):
        raise ValueError(f"Refusing a rollback to {tag}")
    ready = {asset["browser_download_url"] for asset in latest["assets"]
             if asset["state"] == "uploaded" and asset["size"] > 0
             and asset["name"] == asset["browser_download_url"].rsplit("/", 1)[-1]}
    missing = downloads(tag) - ready
    if missing:
        raise ValueError(f"Missing or incomplete release assets: {sorted(missing)}")


def api(path, *args):
    return subprocess.check_output(
        ["gh", "api", f"repos/{REPOSITORY}/{path}", *args], text=True
    ).strip()


def select(tag, expected_sha, verify_downloads=False):
    latest = json.loads(api("releases/latest"))
    tag = tag or latest["tag_name"]
    published = api("releases", "--paginate", "--jq",
                    ".[] | select(.draft == false and .prerelease == false) | .tag_name")
    check_release(tag, latest, published.splitlines())
    sha = api(f"commits/refs/tags/{tag}", "--jq", ".sha")
    if not re.fullmatch("[0-9a-f]{40}", sha) or (expected_sha and expected_sha != sha):
        raise ValueError(f"Release tag {tag} moved or does not match the triggering commit")
    if verify_downloads:
        # Follow GitHub's signed redirects without downloading installers or logging private URLs.
        for url in sorted(downloads(tag)):
            subprocess.run(["curl", "--fail", "--silent", "--show-error", "--head", "--location",
                            "--proto", "=https", "--retry", "3", "--retry-all-errors",
                            "--max-time", "20", "--output", "/dev/null", url], check=True)
    print(f"tag={tag}")
    print(f"sha={sha}")


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links = []
        self.ids = set()
        self.versions = set()

    def handle_data(self, data):
        self.versions.update(m.group() for m in VERSION.finditer(data))

    def handle_starttag(self, tag, attrs):
        for key, value in attrs:
            if key in ("href", "src"):
                self.links.append(value)
            elif key == "id":
                self.ids.add(value)


def check_html(html, tag):
    page = Links()
    page.feed(html)
    page.close()
    external = {link for link in page.links if urlsplit(link).netloc}
    required = downloads(tag) | {HOME, f"{GITHUB}/releases/tag/{tag}",
                                 f"{GITHUB}/blob/{tag}/docs/releases/{tag}.md"}
    optional = {GITHUB, f"{GITHUB}/blob/{tag}/docs/playing.md", f"{GITHUB}/tree/{tag}#安装"}
    errors = (required - external) | (external - required - optional)
    if errors:
        raise ValueError(f"Unexpected or missing links for {tag}: {sorted(errors)}")
    if page.versions != {tag}:
        raise ValueError(f"Stale website version, expected {tag}")
    for link in page.links:
        if link.startswith("#") and link[1:] not in page.ids:
            raise ValueError(f"Unknown anchor {link}")
        if link not in external and not link.startswith("#"):
            yield link


def _strip_markdown(text):
    text = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text)
    text = re.sub(r"[`*_~]", "", text)
    return re.sub(r"\s+", " ", text).strip()


def release_metadata(source, tag):
    notes = source / "docs" / "releases" / f"{tag}.md"
    title = f"青墨行 {tag}"
    summary = "建议更新至最新客户端版本以获取完整体验。"
    if notes.is_file():
        lines = notes.read_text(encoding="utf-8").splitlines()
        body_start = 0
        for idx, raw in enumerate(lines):
            stripped = raw.strip()
            if stripped.startswith("# "):
                title = stripped[2:].strip()
                body_start = idx + 1
                break
        paragraph = []
        for raw in lines[body_start:]:
            stripped = raw.strip()
            if not stripped:
                if paragraph:
                    break
                continue
            if stripped.startswith(("#", "|", "```", "![", ">", "---")):
                if paragraph:
                    break
                continue
            if stripped.startswith(("- ", "* ")):
                if paragraph:
                    break
                paragraph.append(stripped[2:].strip())
                break
            paragraph.append(stripped)
        if paragraph:
            cleaned = _strip_markdown(" ".join(paragraph))
            if cleaned:
                summary = cleaned[:137] + "…" if len(cleaned) > 140 else cleaned
    return {
        "schema": 1,
        "version": tag.removeprefix("v"),
        "tag": tag,
        "title": title,
        "summary": summary,
        "homepage_url": f"{HOME}#download",
        "release_url": f"{GITHUB}/releases/tag/{tag}",
        "downloads": {
            "windows-x86_64": f"{GITHUB}/releases/download/{tag}/SwordMan-{tag}-windows-x86_64-setup.exe",
            "macos-arm64": f"{GITHUB}/releases/download/{tag}/SwordMan-{tag}-macos-arm64.dmg",
            "linux-x86_64": f"{GITHUB}/releases/download/{tag}/SwordMan-{tag}-linux-x86_64.AppImage",
        },
    }


def assemble(source, out, tag=None):
    cargo = tomllib.loads((source / "Cargo.toml").read_text())
    workspace_tag = "v" + cargo["workspace"]["package"]["version"]
    tag = tag or workspace_tag
    version(tag)
    if tag != workspace_tag:
        raise ValueError(f"Cargo version {workspace_tag} differs from {tag}")
    website = source / "website"
    if website.is_symlink() or any(f.is_symlink() for f in website.rglob("*")):
        raise ValueError("Do not publish symlinks")
    if (website / "CNAME").read_text().strip() != "swordman.io" or not (website / ".nojekyll").is_file():
        raise ValueError("Expected swordman.io CNAME and .nojekyll")
    shutil.copytree(website, out)
    html = (out / "index.html").read_bytes()
    paths = list(check_html(html.decode("utf-8"), tag))
    for css in out.rglob("*.css"):
        for link in re.findall(r"""url\(\s*['"]?([^'")\s]+)['"]?\s*\)""", css.read_text()):
            paths.append(str(css.parent.relative_to(out) / link))
    for link in paths:
        url = urlsplit(link)
        path = Path(unquote(url.path))
        if url.scheme or url.netloc or path.is_absolute() or ".." in path.parts:
            raise ValueError(f"Unsafe asset reference {link}")
        target = out / path
        if target.is_file():
            continue
        # Only referenced artwork may be imported from outside website/.
        image = source / path
        if (not path.parts or path.parts[0] not in ("assets", "docs")
                or path.suffix.lower() not in (".png", ".jpg", ".jpeg", ".svg", ".webp", ".gif")
                or not image.is_file() or image.resolve() != image.absolute()):
            raise ValueError(f"Missing or unsupported website asset {link}")
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(image, target)
    manifest = release_metadata(source, tag)
    (out / "version.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    return hashlib.sha256(html).hexdigest()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("select", "build"))
    parser.add_argument("--tag", default="")
    parser.add_argument("--sha", default="")
    parser.add_argument("--verify-downloads", action="store_true")
    parser.add_argument("--source", type=Path, default=Path("."))
    parser.add_argument("--out", type=Path, default=Path("_site"))
    args = parser.parse_args()
    if args.command == "select":
        select(args.tag, args.sha, args.verify_downloads)
    else:
        digest = assemble(args.source, args.out, args.tag)
        print(f"index_hash={digest}")
