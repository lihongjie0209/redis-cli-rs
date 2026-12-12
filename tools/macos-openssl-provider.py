#!/usr/bin/env python3
"""Selected-keg metadata only; no build, download, license or packaging approval."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import stat
import sys

TARGETS = {"aarch64-apple-darwin": "arm64", "x86_64-apple-darwin": "x86_64"}
NOTICE = re.compile(r"license|licence|copying|copyright|notice", re.I)


def encode(value):
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=True) + "\n").encode()


def public_name(value):
    return isinstance(value, str) and bool(re.fullmatch(r"[A-Za-z0-9_.+@-]+", value))


def metadata(root, relative):
    """Never follow child symlinks, including ancestors of a required file."""
    parts = Path(relative).parts
    if not parts or any(p in ("..", ".") for p in parts) or Path(relative).is_absolute():
        raise ValueError("invalid provider-relative path")
    current = root
    for part in parts:
        current = current / part
        try:
            mode = current.lstat().st_mode
        except FileNotFoundError:
            return {"path": relative, "status": "missing"}, None
        if stat.S_ISLNK(mode):
            return {"path": relative, "status": "unsupported-symlink"}, None
    if not stat.S_ISREG(mode):
        return {"path": relative, "status": "unsupported-nonregular"}, None
    data = current.read_bytes()
    return {"path": relative, "status": "present" if data else "empty", "size": len(data),
            "sha256": hashlib.sha256(data).hexdigest()}, data


def inventory(prefix, target, commit):
    if target not in TARGETS or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("unsupported target or invalid full source commit")
    root = Path(prefix).resolve(strict=True)
    if not root.is_dir():
        raise ValueError("selected prefix is not a directory")
    issues = []
    files = []
    header = None
    for relative in ("include/openssl/opensslv.h", "lib/libssl.a", "lib/libcrypto.a", "INSTALL_RECEIPT.json"):
        item, data = metadata(root, relative)
        files.append(item)
        if item["status"] != "present":
            issues.append(relative + ":" + item["status"])
        if relative.endswith("opensslv.h") and data:
            matches = re.findall(rb'^\s*#\s*define\s+OPENSSL_VERSION_TEXT\s+"(OpenSSL [ -~]+)"\s*$', data, re.M)
            if len(matches) == 1:
                header = matches[0].decode("ascii")
            else:
                issues.append("header-version:missing-or-ambiguous")
        if relative.endswith(".a") and data and not data.startswith(b"!<arch>\n"):
            issues.append(relative + ":unsupported-archive-format")
    receipt = {"status": "missing-or-unparsed"}
    receipt_data = metadata(root, "INSTALL_RECEIPT.json")[1]
    if receipt_data:
        try:
            raw = json.loads(receipt_data)
            if not isinstance(raw, dict):
                raise ValueError()
            receipt = {"status": "parsed-whitelist", "fields": {}}
            for key in ("poured_from_bottle", "built_as_bottle"):
                if type(raw.get(key)) is bool:
                    receipt["fields"][key] = raw[key]
            source = raw.get("source")
            if isinstance(source, dict):
                for key in ("tap", "tap_git_head"):
                    value = source.get(key)
                    pattern = r"[A-Za-z0-9_-]+/[A-Za-z0-9_-]+" if key == "tap" else r"[0-9a-f]{40}"
                    if isinstance(value, str) and re.fullmatch(pattern, value):
                        receipt["fields"][key] = value
        except (ValueError, UnicodeError):
            issues.append("receipt:invalid-json")
    recipes = []
    brew = root / ".brew"
    if brew.is_symlink():
        issues.append(".brew:unsupported-symlink")
    elif brew.is_dir():
        leaves = sorted(brew.iterdir())
        if len(leaves) > 1000:
            raise ValueError("selected .brew metadata exceeds 1000 entries")
        for path in leaves:
            if not public_name(path.name):
                issues.append(".brew:unsupported-leaf-name")
                continue
            item, _ = metadata(root, ".brew/" + path.name)
            recipes.append(item)
    else:
        issues.append(".brew:missing-or-nondirectory")
    notices, skips = [], []
    count = 0

    def walk(directory, depth):
        nonlocal count
        for path in sorted(directory.iterdir()):
            count += 1
            if count > 10000:
                raise ValueError("selected provider inventory exceeds 10000 entries")
            relative = path.relative_to(root).as_posix()
            if not public_name(path.name):
                skips.append({"status": "unsupported-leaf-name", "depth": depth})
                continue
            mode = path.lstat().st_mode
            if stat.S_ISLNK(mode):
                skips.append({"path": relative, "status": "symlink-not-followed"})
            elif stat.S_ISDIR(mode):
                if depth < 4:
                    walk(path, depth + 1)
                else:
                    skips.append({"path": relative, "status": "depth-limit"})
            elif NOTICE.search(path.name):
                notices.append(metadata(root, relative)[0])
    walk(root, 1)
    # Ruby is not evaluated or heuristically parsed. Even several SHA literals
    # cannot establish whether a declaration is source or bottle metadata.
    issues.extend(("source-declaration:unparsed", "installed-package-version:unparsed", "recipe-commit:unparsed"))
    if not notices:
        issues.append("notice-candidates:missing")
    return {"schema": 1, "scope": "selected-provider-metadata-only", "status": "incomplete-not-packaging-accepted",
            "target": target, "source_commit": commit, "provider": "selected-homebrew-keg",
            "header_version_text": header, "files": files, "receipt": receipt, "recipe_metadata": recipes,
            "source_declaration": {"status": "unparsed", "verification": "no-source-bytes-verified"},
            "architecture": {"status": "not-inspected"}, "notice_candidates": notices,
            "skips": skips, "issues": issues}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--target", choices=TARGETS, required=True)
    parser.add_argument("--source-commit", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        if platform.system() != "Darwin" or platform.machine() != TARGETS[args.target]:
            raise ValueError("requires native Darwin with target-matching machine")
        result = inventory(args.prefix, args.target, args.source_commit)
        # O_EXCL preserves existing files, including dangling output symlinks.
        with args.output.open("xb") as output:
            output.write(encode(result))
    except ValueError as error:
        print("provider metadata failed: " + str(error), file=sys.stderr)
        return 1
    except OSError as error:
        # Do not stringify OSError: its filename may disclose private roots.
        print("provider metadata I/O failed (errno " + str(error.errno) + "); require readable selected provider and fresh writable output", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
