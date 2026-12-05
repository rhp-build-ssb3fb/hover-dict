#!/usr/bin/env python3
# Build the optional dictionary packs published to the "packs" release of this repo.
# Packs use the shared format: <id>-<version>.zip containing manifest.json + .tsv.gz files
# with a head/text/extra header row, extracted to %APPDATA%\VidLingoDictionaries\packs\<id>\.
import gzip, hashlib, io, json, os, re, sys, tarfile, tempfile, time, urllib.request, zipfile
import xml.etree.ElementTree as ET

NS = "{http://www.tei-c.org/ns/1.0}"
import datetime
TODAY = datetime.date.today().isoformat()
FD_VER = "0.6.3"
FD_URL = "https://download.freedict.org/dictionaries/eng-ara/%s/freedict-eng-ara-%s.src.tar.xz" % (FD_VER, FD_VER)
FD_ID = "freedict-eng-ara"
KOR = {
    "id": "koreader-en-ar",
    "name": "koreader-dicts English-Arabic (StarDict, upstream)",
    "version": "2026.09.11",
    "size": 12266650,
    "url": "https://github.com/DanielGregorini/koreader-dicts/releases/latest/download/en-ar.zip",
    "licence": "CC-BY-SA-4.0",
    "lang": "en-ar",
    "kinds": ["words"],
    "type": "upstream-zip",
    "optional": True,
}
FD_NOTE = ("FreeDict English-Arabic is licensed GPL-2.0-or-later and is NOT bundled with HoverDict. "
           "It is an optional separate pack. If you redistribute it, keep COPYING with it. "
           "Source: https://freedict.org/")


def fetch(url, path):
    if os.path.exists(path) and os.path.getsize(path) > 1000:
        print("cached", path)
        return path
    last = None
    for attempt in range(3):
        try:
            print("download", url, "attempt", attempt + 1)
            req = urllib.request.Request(url, headers={"User-Agent": "hoverdict-packbuilder"})
            with urllib.request.urlopen(req, timeout=300) as r, open(path, "wb") as f:
                while True:
                    b = r.read(1 << 20)
                    if not b:
                        break
                    f.write(b)
            if os.path.getsize(path) > 1000:
                return path
            last = "file too small"
        except Exception as ex:
            last = ex
            print("  download failed:", ex)
            time.sleep(5)
    raise RuntimeError("download failed: %s" % last)


def parse_tei(xml_path):
    rows = []
    tree = ET.parse(xml_path)
    root = tree.getroot()
    for ent in root.iter(NS + "entry"):
        orth = None
        for o in ent.iter(NS + "orth"):
            if o.text and o.text.strip():
                orth = o.text.strip()
                break
        if not orth:
            continue
        trans, examples = [], []
        for cit in ent.iter(NS + "cit"):
            t = cit.get("type") or ""
            txt = " ".join((q.text or "").strip() for q in cit.iter(NS + "quote")).strip()
            if not txt:
                continue
            if t == "trans":
                if txt not in trans:
                    trans.append(txt)
            elif t in ("example", "trans-notes", "note"):
                if t == "example" and txt not in examples:
                    examples.append(txt)
        if not trans and not examples:
            continue
        rows.append((orth, "\n".join(trans) if trans else "", " | ".join(examples)))
    return rows


def build_freedict(out_dir):
    tmpdir = tempfile.mkdtemp(prefix="fd-src-")
    tmp = os.path.join(tmpdir, "freedict-src.tar.xz")
    fetch(FD_URL, tmp)
    tei = None
    copying = None
    with tarfile.open(tmp, "r:xz") as tf:
        for m in tf.getmembers():
            if not m.isfile():
                continue
            if m.name.endswith(".tei") and tei is None:
                tei = tf.extractfile(m).read()
            elif os.path.basename(m.name) == "COPYING" and copying is None:
                copying = tf.extractfile(m).read()
    if tei is None:
        raise SystemExit("no .tei in tarball")
    src = os.path.join(tmpdir, "eng-ara.tei")
    open(src, "wb").write(tei)
    rows = parse_tei(src)
    print("freedict rows", len(rows))
    if not rows:
        raise SystemExit("no rows parsed")
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0) as gz:
        gz.write("head\ttext\textra\n".encode("utf-8"))
        for h, t, e in rows:
            gz.write(("%s\t%s\t%s\n" % (h.replace("\t", " "), t.replace("\t", " "), e.replace("\t", " "))).encode("utf-8"))
    data = buf.getvalue()
    manifest = {
        "format": 1,
        "id": FD_ID,
        "name": "FreeDict English-Arabic (optional, GPL)",
        "version": FD_VER,
        "built": TODAY,
        "licence": "GPL-2.0-or-later",
        "licence_note": FD_NOTE,
        "source_url": FD_URL,
        "lang": "en-ar",
        "optional": True,
        "counts": {"entries": len(rows)},
        "files": [{"name": "data.tsv.gz", "kind": "words", "columns": ["head", "text", "extra"]}],
    }
    zpath = os.path.join(out_dir, "%s-%s.zip" % (FD_ID, FD_VER))
    with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("manifest.json", json.dumps(manifest, ensure_ascii=False, indent=2))
        z.writestr("data.tsv.gz", data)
        if copying:
            z.writestr("COPYING", copying)
    return zpath, manifest


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def main():
    out_dir = sys.argv[1] if len(sys.argv) > 1 else "packs"
    os.makedirs(out_dir, exist_ok=True)
    index = {"format": 1, "updated": TODAY, "packs": []}
    try:
        zpath, man = build_freedict(out_dir)
        index["packs"].append({
            "id": man["id"], "name": man["name"], "version": man["version"],
            "size": os.path.getsize(zpath), "sha256": sha256(zpath),
            "url": "https://github.com/rhp-build-ssb3fb/hover-dict/releases/download/packs/" + os.path.basename(zpath),
            "licence": man["licence"], "licence_note": man["licence_note"],
            "lang": man["lang"], "kinds": ["words"], "optional": True, "type": "hoverdict-pack",
        })
        print("built", zpath)
    except Exception as ex:
        print("freedict pack FAILED:", ex)
    index["packs"].append(dict(KOR))
    open(os.path.join(out_dir, "index.json"), "w", encoding="utf-8").write(json.dumps(index, ensure_ascii=False, indent=2))
    print("index entries:", len(index["packs"]))
    for p in index["packs"]:
        print(" ", p["id"], p["version"], p.get("size"))


if __name__ == "__main__":
    main()
