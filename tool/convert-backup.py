# /// script
# requires-python = ">=3.11"
# dependencies = ["PyNaCl==1.6.2"]
# ///
"""Offline 0.31.72 → generation one. Decrypted data stays in memory."""

import argparse
import base64
import getpass
import json
import math
import os
from pathlib import Path
import sqlite3
import struct
import sys
import time


ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "apps/nsh-client/src"
SCHEMA = [
    SRC / "infrastructure/database/schema/system.sql",
    SRC / "infrastructure/database/schema/health.sql",
    ROOT / "crates/navi-finance/src/schema.sql",
    SRC / "features/assistant/persistence/schema.sql",
    SRC / "infrastructure/database/schema/extensions.sql",
]
# Never copy authorizations, executable bytes, service work or device-local state.
SKIP = {
    "ext_grants",
    "ext_packages",
    "ext_state",
    "ext_audit",
    "ext_event_clock",
    "ext_pair_grants",
    "ext_import_hook_batches",
    "weight_revisions",
    "scale_drafts",
    "device_auto_record",
    "securities_catalog",
    "finance_budget",  # 0.31.72 kept this in device preferences, outside NWBK.
    "finance_daily_bars",
    "finance_market_quotes",
}


class ConversionError(ValueError):
    """A public error message that never contains imported values."""


def require(condition, message):
    if not condition:
        raise ConversionError(message)


def cipher(password, salt):
    from nacl import pwhash, secret

    return secret.Aead(
        pwhash.argon2id.kdf(32, password, salt, opslimit=3, memlimit=33554432)
    )


def decrypt(file, password, version, schema):
    require(file[:5] == b"NWBK" + bytes([version]), "备份版本不匹配")
    end = 9 + int.from_bytes(file[5:9], "little")
    require(9 < end <= 65545 and end + 16 <= len(file), "备份头损坏")
    header = json.loads(file[9:end])
    require(
        isinstance(header, dict)
        and header.get("schema") == schema
        and (
            header.get("kdf"),
            header.get("memory_kib"),
            header.get("passes"),
            header.get("lanes"),
        )
        == ("argon2id", 32768, 3, 1),
        "不是指定版本的标准备份",
    )
    salt = base64.b64decode(header["salt"], validate=True)
    nonce = base64.b64decode(header["nonce"], validate=True)
    return cipher(password, salt).decrypt(file[end:], file[:5] + file[9:end], nonce)


def encrypt(bundle, password):
    salt, nonce = os.urandom(16), os.urandom(24)
    header = json.dumps(
        dict(
            kdf="argon2id",
            memory_kib=32768,
            passes=3,
            lanes=1,
            salt=base64.b64encode(salt).decode(),
            nonce=base64.b64encode(nonce).decode(),
            created_at_ms=time.time_ns() // 1000000,
            schema=1,
        )
    ).encode()
    prefix = b"NWBK\x03"
    data = cipher(password, salt).encrypt(bundle, prefix + header, nonce).ciphertext
    return prefix + struct.pack("<I", len(header)) + header + data


def split_bundle(data):
    require(data[:4] == b"NWBD", "备份内容损坏")
    end = 8 + struct.unpack_from("<I", data, 4)[0]
    count = struct.unpack_from("<I", data, end)[0]
    pos = end + 4
    seen = set()
    for _ in range(count):
        length = struct.unpack_from("<H", data, pos)[0]
        pos += 2
        name = data[pos : pos + length]
        require(
            0 < length <= 128
            and not name.startswith(b".")
            and name not in seen
            and all(
                chr(c).isascii() and (chr(c).isalnum() or c in b"._-") for c in name
            ),
            "照片名无效或重复",
        )
        seen.add(name)
        pos += length
        pos += 4 + struct.unpack_from("<I", data, pos)[0]
    require(pos == len(data), "照片包损坏")
    return data[8:end], data[end:], count


def normalize_measurement(preview):
    # Version 67 could still contain the original AFU ADC representation.
    versions = {
        "afu_wl_scale27_bia_v1": "segal_bia_v1",
        "afu_wl_scale27_wu2015_ffm_v1": "wu2015_ffm_v1",
        "afu_wl_scale27_sun2003_ffm_tbw_v1": "sun2003_ffm_tbw_v1",
    }
    preview.setdefault(
        "source", {"extension": "local-measurement", "version": "legacy"}
    )
    reading = preview["measurement"]
    original = reading["algorithm_version"]
    raw = reading.pop("raw_impedances", [])
    if original not in versions:
        require(not raw, "体脂秤存在无法识别的原始读数")
        return
    grams = reading["weight_grams"]
    require(
        0 < grams <= 0x3FFFF
        and len(raw) <= 5
        and all(0 <= v <= 65535 and int(v) == v for v in raw),
        "体脂秤原始读数无效",
    )
    resistance = None
    if raw:
        resistance = raw[-1] if len(raw) == 5 else raw[0]
        if len(raw) < 5 and resistance >= 1500:
            ohms = (resistance - 1000 - grams / 1000 * 4) / 6
            resistance = math.floor(ohms * 100 + 0.5) / 100
        if not 100 <= resistance <= 1500:
            resistance = None
    require(reading.get("resistance_ohm") == resistance, "体脂秤原始读数和电阻不一致")
    reading["algorithm_version"] = versions[original]


def normalize_capture(draft):
    require(
        not draft.pop("legacy_meal", None) and not draft.pop("question", None),
        "请先在旧版处理早期饮食或问答草稿，再重新备份",
    )
    primary = draft.pop("photo", None)
    turns = draft.get("transcript", [])
    if primary and not turns:
        attached = draft.setdefault("attachments", [])
        if primary not in attached:
            attached.insert(0, primary)
    for turn in turns:
        if "Owner" in turn:
            owner = turn["Owner"]
            if owner.pop("photo", False) and not owner.get("images"):
                require(primary, "记录草稿缺少原图引用")
                owner["images"] = [primary]
    for record in draft.get("records", []):
        if "Meal" in record:
            meal = record["Meal"]
            require(
                meal.get("source_image") not in (None, "Legacy"),
                "请先在旧版确认或放弃早期饮食草稿，再重新备份",
            )


def normalize_plan(plan):
    require(isinstance(plan, dict), "无法识别复盘计划")
    for old, key in (("drill_down", "links"), ("basis", "checkpoints")):
        if old in plan:
            require(key not in plan, "复盘计划存在冲突字段")
            plan[key] = plan.pop(old)
    links = plan.setdefault("links", [])
    if isinstance(links, bool):
        plan["links"] = [{"from": "category", "step": "merchant", "when": "top"}] if links else []
    checkpoints = plan.setdefault("checkpoints", [])
    if checkpoints is None:
        plan["checkpoints"] = []
    elif isinstance(checkpoints, dict):
        require("revision" in checkpoints and checkpoints.keys() <= {"category", "revision"},
                "复盘计划的分析依据不完整")
        category = checkpoints.get("category")
        plan["checkpoints"] = [{
            "source": "category",
            "leader": {"Category": category} if category is not None else None,
            "revision": checkpoints["revision"],
        }]
    require(isinstance(plan["links"], list) and isinstance(plan["checkpoints"], list),
            "无法识别复盘计划")


def normalize_rows(db):
    # The assistant accounts for serialized UTF-8 bytes, not JSON character count.
    composers = db.execute("""
        SELECT session_id, body FROM assistant_composers
        WHERE json_type(body, '$.workspace.muted_until') IS NOT NULL
           OR json_type(body, '$.workspace.plan') IS NOT NULL
           OR json_array_length(body, '$.workspace.routines') > 0
    """)
    for session, previous in composers.fetchall():
        composer = json.loads(previous)
        workspace = composer.get("workspace")
        if not workspace:
            continue
        workspace.pop("muted_until", None)
        if workspace.get("plan") is not None:
            normalize_plan(workspace["plan"])
        for routine in workspace.get("routines", []):
            normalize_plan(routine)
        current = json.dumps(composer, ensure_ascii=False, separators=(",", ":"))
        if previous == current:
            continue
        delta = len(current.encode()) - len(previous.encode())
        db.execute(
            "UPDATE assistant_composers SET body=? WHERE session_id=?",
            (current, session),
        )
        db.execute(
            "UPDATE assistant_sessions SET stored_bytes=stored_bytes+? WHERE id=?",
            (delta, session),
        )
    for day, body in db.execute("SELECT day, body FROM scale_measurements").fetchall():
        saved = json.loads(body)
        normalize_measurement(saved["preview"])
        db.execute(
            "UPDATE scale_measurements SET body=? WHERE day=?",
            (json.dumps(saved, ensure_ascii=False, separators=(",", ":")), day),
        )
    for key, body in db.execute("SELECT id, body FROM capture_drafts").fetchall():
        draft = json.loads(body)
        normalize_capture(draft)
        db.execute(
            "UPDATE capture_drafts SET body=? WHERE id=?",
            (json.dumps(draft, ensure_ascii=False, separators=(",", ":")), key),
        )
    require(
        not db.execute("""
        SELECT 1 FROM assistant_proposals
        WHERE json_extract(body, '$.kind.kind') IN ('extension', 'capture', 'records')
    """).fetchone(),
        "请先在旧版处理待确认的旧式记录或扩展安装提案，再重新备份",
    )
    for (body,) in db.execute("SELECT body FROM finance_import_drafts"):
        draft = json.loads(body)
        require(
            draft.get("parsed") and not draft.get("text"),
            "请先在旧版处理未解析的账单，再重新备份",
        )
    db.execute("UPDATE finance_import_drafts SET body=json_remove(body,'$.text')")


def rebuild(raw):
    require(raw[:16] == b"SQLite format 3\0", "数据库损坏")
    require(
        all(
            hasattr(sqlite3.Connection, method)
            for method in ("serialize", "deserialize")
        ),
        "请使用带 SQLite serialize/deserialize 的 Python 3.11+",
    )
    source = sqlite3.connect(":memory:")
    target = sqlite3.connect(":memory:")
    try:
        # VACUUM INTO snapshots can carry WAL header flags but have no sidecars.
        source.deserialize(raw[:18] + b"\x01\x01" + raw[20:])
        source.executescript(
            "PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; PRAGMA temp_store=MEMORY;"
        )
        require(
            source.execute("PRAGMA user_version").fetchone() == (67,),
            "请用 0.31.72 重新导出备份",
        )
        require(
            source.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
            "源数据库损坏",
        )
        target.executescript("PRAGMA temp_store=MEMORY; PRAGMA foreign_keys=OFF;")
        for path in SCHEMA:
            target.executescript(path.read_text())
        target.execute("DELETE FROM assistant_threads")
        tables = target.execute(
            "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'"
        ).fetchall()
        for (name,) in tables:
            if name in SKIP:
                continue
            # Identifiers come only from the checked-in destination schema.
            require(
                source.execute(
                    "SELECT type FROM sqlite_schema WHERE name=?", (name,)
                ).fetchone()
                == ("table",),
                "源表缺失：" + name,
            )
            columns = [row[1] for row in target.execute(f"PRAGMA table_info({name})")]
            rows = source.execute(f"SELECT {','.join(columns)} FROM {name}")
            target.executemany(
                f"INSERT INTO {name} VALUES ({','.join('?' for _ in columns)})", rows
            )

        normalize_rows(target)
        target.execute("DELETE FROM weight_revisions")
        target.execute("PRAGMA user_version=1")
        target.commit()
        require(
            not target.execute("PRAGMA foreign_key_check").fetchone(), "数据关联损坏"
        )
        require(
            target.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
            "新库检查失败",
        )
        require(
            target.execute(
                "SELECT 1 FROM assistant_threads WHERE id='assistant:main'"
            ).fetchone(),
            "主对话缺失",
        )
        counts = {
            t: target.execute(f"SELECT count(*) FROM {t}").fetchone()[0]
            for t in (
                "finance_transactions",
                "finance_trades",
                "meals",
                "weights",
                "assistant_messages",
                "assistant_memory_versions",
                "ext_events",
                "ext_private_data",
            )
        }
        target.execute("VACUUM")
        return target.serialize(), counts
    finally:
        source.close()
        target.close()


def convert(file, password):
    raw, photos, count = split_bundle(decrypt(file, password, 2, 67))
    database, counts = rebuild(raw)
    bundle = b"NWBD" + struct.pack("<I", len(database)) + database + photos
    sealed = encrypt(bundle, password)
    require(decrypt(sealed, password, 3, 1) == bundle, "输出校验失败")
    return sealed, dict(counts, photos=count)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    require(sys.stdin.isatty(), "请在交互式终端输入口令")
    require(not args.destination.exists(), "输出文件已存在，请指定新的文件名")
    output, counts = convert(
        args.source.read_bytes(), getpass.getpass("0.31.72 备份口令：").encode()
    )
    fd = os.open(args.destination, os.O_CREAT | os.O_WRONLY | os.O_EXCL, 0o600)
    try:
        with os.fdopen(fd, "wb") as out:
            out.write(output)
            out.flush()
            os.fsync(out.fileno())
    except BaseException:
        args.destination.unlink(missing_ok=True)
        raise
    print("已转换，沿用原口令。请在新版预览、恢复并核对：", json.dumps(counts))


if __name__ == "__main__":
    from nacl import exceptions

    try:
        main()
    except (
        ValueError,
        OSError,
        KeyError,
        TypeError,
        AttributeError,
        OverflowError,
        struct.error,
        sqlite3.Error,
        exceptions.CryptoError,
    ) as error:
        sys.exit(
            "转换失败："
            + (
                str(error)
                if isinstance(error, ConversionError)
                else "口令错误、备份损坏或文件不可读写"
            )
        )
