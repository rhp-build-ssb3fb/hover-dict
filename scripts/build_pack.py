import sys, os, re, json, gzip, bz2, collections, heapq

out_dir = sys.argv[1]
wikt_gz = sys.argv[2]
tat_dir = sys.argv[3] if len(sys.argv) > 3 else None
wn_tgz = sys.argv[4] if len(sys.argv) > 4 else None
awn_tab = sys.argv[5] if len(sys.argv) > 5 else None
cmu_path = sys.argv[6] if len(sys.argv) > 6 else None
stats = []


def esc(t):
    return t.replace("\t", " ").replace("\r", "").replace("\n", "\\n")


def clean(t):
    return re.sub(r"\s+", " ", t).strip()


# ---- English Wiktionary: English words with Arabic translations ----
en_ar = collections.defaultdict(lambda: collections.OrderedDict())
ar_en = collections.defaultdict(list)
ents = 0
idioms = {}
usage = {}
PHR = ("phrase", "proverb", "prep_phrase", "adv_phrase", "adj_phrase", "verb_phrase", "prepositional phrase", "adverbial phrase")
with gzip.open(wikt_gz, "rb") as f:
    for line in f:
        isen = b'"lang_code": "en"' in line
        if b'"ar"' not in line and not isen:
            continue
        try:
            e = json.loads(line)
        except Exception:
            continue
        if e.get("lang_code") != "en":
            continue
        tr = [t for t in e.get("translations", []) if t.get("lang_code") == "ar" and t.get("word")]
        w = e.get("word", "")
        if not w or len(w) > 60:
            continue
        pos = e.get("pos", "")
        sens = e.get("senses", [])
        # idioms, phrases and proverbs (English definitions)
        if " " in w and len(w) <= 60 and w not in idioms:
            idi = (pos in PHR or pos.startswith("verb") or any("idiomatic" in s.get("tags", []) for s in sens)
                   or any("phrasal" in " ".join(s.get("tags", [])) for s in sens))
            if idi:
                parts = []
                for s in sens[:4]:
                    g = s.get("glosses", [])
                    if not g or g[0].startswith(("alternative", "Alternative", "misspelling", "Misspelling")):
                        continue
                    t = clean(g[0])[:220]
                    ex = [clean(x.get("text", "")) for x in s.get("examples", []) if x.get("type") == "example" and 10 < len(x.get("text", "")) < 160]
                    if ex:
                        t += "\nex: " + ex[0]
                    parts.append("%d. %s" % (len(parts) + 1, t))
                if parts:
                    idioms[w] = "[%s]\n%s" % (pos, "\n".join(parts))
        # usage examples for single plain words
        if w.isalpha() and w.islower() and len(w) <= 14 and pos in ("noun", "verb", "adj", "adv"):
            ex = []
            for s in sens:
                for x in s.get("examples", []):
                    tx = clean(x.get("text", ""))
                    if x.get("type") == "example" and 25 < len(tx) < 130 and tx not in ex:
                        ex.append(tx)
            if ex:
                lst = usage.setdefault(w, [])
                for tx in ex[:2]:
                    if len(lst) < 3 and tx not in lst:
                        lst.append(tx)
        if not tr:
            continue
        ents += 1
        for t in tr:
            a = clean(t["word"])
            sense = clean(t.get("sense", ""))[:60]
            tags = t.get("tags", [])
            if "Egyptian-Arabic" in tags:
                a += " (Egyptian)"
            elif any(x.endswith("Arabic") and x != "Egyptian-Arabic" for x in tags):
                a += " (dialect)"
            key = (pos, sense)
            lst = en_ar[w.lower()].setdefault(key, [])
            if a not in lst and len(lst) < 12:
                lst.append(a)
            if len(ar_en[t["word"]]) < 8:
                item = "[%s] %s%s" % (pos, w, " (%s)" % sense if sense else "")
                if item not in ar_en[t["word"]]:
                    ar_en[t["word"]].append(item)

with gzip.open(os.path.join(out_dir, "wiktionary-enwikt-en-ar.tsv.gz"), "wt", encoding="utf-8") as f:
    n = 0
    for w, groups in en_ar.items():
        lines = []
        for (pos, sense), arr in list(groups.items())[:10]:
            lines.append("[%s] %s%s" % (pos, ("%s: " % sense) if sense else "", "\u060c ".join(arr)))
        f.write("%s\t%s\n" % (w, esc("\\n".join(lines))))
        n += 1
stats.append("English Wiktionary translations (EN->AR): %d English words, %d source entries" % (n, ents))
with gzip.open(os.path.join(out_dir, "wiktionary-enwikt-ar-en.tsv.gz"), "wt", encoding="utf-8") as f:
    n = 0
    for w, items in ar_en.items():
        f.write("%s\t%s\n" % (w, esc("\\n".join(items))))
        n += 1
stats.append("English Wiktionary translations (AR->EN): %d Arabic words" % n)

if idioms:
    with gzip.open(os.path.join(out_dir, "wiktionary-enwikt-idioms.tsv.gz"), "wt", encoding="utf-8") as f:
        for w, t in idioms.items():
            f.write("%s\t%s\n" % (w, esc(t)))
    stats.append("English Wiktionary idioms, phrases and proverbs (English definitions + examples): %d" % len(idioms))
with gzip.open(os.path.join(out_dir, "wiktionary-enwikt-usage.tsv.gz"), "wt", encoding="utf-8") as f:
    for w, lst in usage.items():
        f.write("%s\t%s\n" % (w, esc("Usage examples:\n" + "\n".join("- " + x for x in lst))))
stats.append("English Wiktionary usage example sentences: %d words" % len(usage))

# ---- Arabic WordNet (OMW, CC BY-SA 3.0) linked to Princeton WordNet 3.0 ----
if wn_tgz and awn_tab:
    import tarfile
    awn = collections.defaultdict(list)
    with open(awn_tab, encoding="utf-8") as fh:
        for l in fh:
            p = l.rstrip("\n").split("\t")
            if len(p) >= 3 and p[1] == "arb:lemma":
                awn[p[0]].append(p[2])
    en2 = collections.defaultdict(list)
    ar2 = collections.defaultdict(list)
    nsyn = 0
    with tarfile.open(wn_tgz) as tf:
        for m in tf.getmembers():
            base = os.path.basename(m.name)
            if base not in ("data.noun", "data.verb", "data.adj", "data.adv"):
                continue
            for raw in tf.extractfile(m).read().decode("utf-8", "replace").splitlines():
                if raw.startswith("  ") or " | " not in raw:
                    continue
                left, gloss = raw.split(" | ", 1)
                tok = left.split()
                typ = "a" if tok[2] == "s" else tok[2]
                key = tok[0] + "-" + typ
                if key not in awn:
                    continue
                nsyn += 1
                wc = int(tok[3], 16)
                words = [re.sub(r"\(.*?\)$", "", tok[4 + 2 * i].replace("_", " ")) for i in range(wc)]
                g = clean(gloss.split("; ")[0])[:300]
                pos = {"n": "noun", "v": "verb", "a": "adj", "r": "adv"}[typ]
                arl = list(dict.fromkeys(awn[key]))[:10]
                for w in words:
                    if len(en2[w.lower()]) < 8:
                        en2[w.lower()].append("[%s] (%s) %s" % (pos, g, "\u060c ".join(arl)))
                for a in arl:
                    if len(ar2[a]) < 8:
                        ar2[a].append("[%s] %s (%s)" % (pos, ", ".join(words[:5]), g))
    with gzip.open(os.path.join(out_dir, "awn-wordnet-ar.tsv.gz"), "wt", encoding="utf-8") as f:
        for w, items in en2.items():
            f.write("%s\t%s\n" % (w, esc("\\n".join(items))))
        for w, items in ar2.items():
            f.write("%s\t%s\n" % (w, esc("\\n".join(items))))
    stats.append("Arabic WordNet (AWN v2 via OMW, CC BY-SA 3.0): %d synsets, %d English words, %d Arabic lemmas" % (nsyn, len(en2), len(ar2)))

# ---- CMUdict pronunciations (BSD-2) ----
if cmu_path:
    IPA = {"AA": "\u0251", "AE": "\u00e6", "AH": "\u028c", "AO": "\u0254", "AW": "a\u028a", "AY": "a\u026a", "B": "b", "CH": "t\u0283", "D": "d", "DH": "\u00f0", "EH": "\u025b", "ER": "\u025d", "EY": "e\u026a", "F": "f", "G": "\u0261", "HH": "h", "IH": "\u026a", "IY": "i", "JH": "d\u0292", "K": "k", "L": "l", "M": "m", "N": "n", "NG": "\u014b", "OW": "o\u028a", "OY": "\u0254\u026a", "P": "p", "R": "\u0279", "S": "s", "SH": "\u0283", "T": "t", "TH": "\u03b8", "UH": "\u028a", "UW": "u", "V": "v", "W": "w", "Y": "j", "Z": "z", "ZH": "\u0292"}
    def ipa(ph):
        out = []
        for p in ph:
            st = p[-1] if p[-1].isdigit() else ""
            b = p.rstrip("012")
            s = IPA.get(b, "")
            if b == "AH" and st == "0":
                s = "\u0259"
            elif b == "ER" and st == "0":
                s = "\u025a"
            if st == "1":
                s = "\u02c8" + s
            elif st == "2":
                s = "\u02cc" + s
            out.append(s)
        return "".join(out)
    cm = {}
    with open(cmu_path, encoding="utf-8", errors="replace") as fh:
        for l in fh:
            p = l.split("#")[0].split()
            if len(p) < 2:
                continue
            w = re.sub(r"\(\d+\)$", "", p[0])
            if not re.fullmatch(r"[a-z][a-z'-]*", w):
                continue
            v = "/%s/" % ipa(p[1:])
            lst = cm.setdefault(w, [])
            if v not in lst and len(lst) < 3:
                lst.append(v)
    with gzip.open(os.path.join(out_dir, "cmudict-en.tsv.gz"), "wt", encoding="utf-8") as f:
        for w, lst in cm.items():
            f.write("%s\t%s\n" % (w, "Pronunciation (US): " + "  ".join(lst)))
    stats.append("CMUdict US pronunciations (BSD-2): %d words" % len(cm))

# ---- Tatoeba English-Arabic sentence pairs ----
if tat_dir:
    def rd(p):
        with bz2.open(os.path.join(tat_dir, p), "rt", encoding="utf-8") as fh:
            for l in fh:
                yield l.rstrip("\n").split("\t")
    eng = {}
    ara = {}
    for r in rd("eng_sentences.tsv.bz2"):
        if len(r) >= 3:
            eng[r[0]] = r[2]
    for r in rd("ara_sentences.tsv.bz2"):
        if len(r) >= 3:
            ara[r[0]] = r[2]
    pairs = []
    seen = set()
    for r in rd("eng-ara_links.tsv.bz2"):
        if len(r) >= 2 and r[0] in eng and r[1] in ara and (r[0], r[1]) not in seen:
            seen.add((r[0], r[1]))
            pairs.append((eng[r[0]], ara[r[1]]))
    idx = collections.defaultdict(list)

    def put(key, i, L):
        h = idx[key]
        if len(h) < 4:
            heapq.heappush(h, (-L, i))
        elif -h[0][0] > L:
            heapq.heapreplace(h, (-L, i))

    for i, (a, b) in enumerate(pairs):
        L = len(a)
        for tkn in set(re.findall(r"[a-z][a-z']{2,}", a.lower())):
            put(tkn, i, L)
        for tkn in set(re.findall(r"[\u0621-\u064A]{3,}", b)):
            put(tkn, i, L)
    n = 0
    with gzip.open(os.path.join(out_dir, "tatoeba-en-ar.tsv.gz"), "wt", encoding="utf-8") as f:
        for i, (a, b) in enumerate(pairs):
            f.write("%s\t%s\n" % (esc(a), esc(b)))
            f.write("%s\t%s\n" % (esc(b), esc(a)))
            n += 2
        for k, h in idx.items():
            if len(k) > 25:
                continue
            items = sorted((-x[0], x[1]) for x in h)
            txt = "\\n".join("%s\\n%s\\n" % (esc(pairs[j][0]), esc(pairs[j][1])) for _, j in items)
            f.write("%s\t%s\n" % (k, txt))
            n += 1
    stats.append("Tatoeba EN-AR: %d sentence pairs, %d lines total (sentence lookup both ways + word examples)" % (len(pairs), n))

with open("pack-stats.txt", "w", encoding="utf-8") as f:
    f.write("\n".join(stats) + "\n")
print("\n".join(stats), file=sys.stderr)
