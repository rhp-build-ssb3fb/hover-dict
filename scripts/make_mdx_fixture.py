#!/usr/bin/env python3
"""Build a small MDict (.mdx) test file whose block index is encrypted, the way
Al-Mawrid and the Cambridge English-Arabic files are: the header says
Encrypted="2", the key-block index region is not a zlib stream, and the key and
record blocks are plain zlib. The words and definitions here are written for the
test; nothing is copied from a real dictionary.

usage: make_mdx_fixture.py out.mdx
"""
import struct, sys, zlib

ENTRIES = [
    ("harbourlight",
     '<link rel="stylesheet" type="text/css" href="fixture.css" />'
     '<br><div class="entry">harbourlight</div><span class="Phonetic">\u02c8h\u0251\u02d0b\u0259la\u026at</span>'
     '<br><br><div class="pos">n.</div><br><ol><li>\u0636\u0648\u0621 '
     '\u0627\u0644\u0645\u064a\u0646\u0627\u0621: \u0646\u0648\u0631 \u064a\u064f\u0631\u0641\u0639 '
     '\u0644\u062f\u0644\u0627\u0644\u0629 \u0627\u0644\u0633\u0641\u0646 \u0639\u0644\u0649 '
     '\u0627\u0644\u0645\u062f\u062e\u0644.</li><li>\u0636\u0648\u0621 '
     '\u0627\u0644\u0631\u0635\u064a\u0641 \u0641\u064a \u0627\u0644\u0644\u064a\u0644.</li></ol>'),
    ("absolutism",
     '<link rel="stylesheet" type="text/css" href="fixture.css" />'
     '<br><div class="entry">absolutism</div><span class="Phonetic">\u02c8\u00e6bs\u0259lu\u02d0t\u026az\u0259m</span>'
     '<br><br><div class="pos">n.</div><br><ol><li>\u0627\u0644\u0627\u0633\u062a\u0628\u062f\u0627\u062f\u064a\u0629: '
     '\u0646\u0638\u0631\u064a\u0629 \u0633\u064a\u0627\u0633\u064a\u0629 \u062a\u062c\u0639\u0644 '
     '\u0627\u0644\u0633\u0644\u0637\u0629 \u0628\u064a\u062f \u062d\u0627\u0643\u0645 \u0648\u0627\u062d\u062f.'
     '<li>\u0645\u0628\u062f\u0623 \u0645\u0637\u0644\u0642.</li></ol>'),
    ("car",
     '<link rel="stylesheet" type="text/css" href="fixture.css" />'
     '<br><div class="entry">car</div><span class="Phonetic">k\u0251\u02d0</span>'
     '<br><br><div class="pos">n.</div><ol><li>\u0633\u064a\u0627\u0631\u0629: '
     '\u0645\u0631\u0643\u0628\u0629 \u0630\u0627\u062a \u0623\u0631\u0628\u0639 \u0639\u062c\u0644\u0627\u062a.</li></ol>'),
    ("harbour",
     '<link rel="stylesheet" type="text/css" href="fixture.css" />'
     '<br><div class="entry">harbour</div><br><br><div class="pos">n.</div>'
     '<ol><li>\u0645\u064a\u0646\u0627\u0621: \u0645\u0643\u0627\u0646 \u062a\u0631\u0633\u0648 '
     '\u0641\u064a\u0647 \u0627\u0644\u0633\u0641\u0646.</li></ol>'),
    ("quay",
     '<link rel="stylesheet" type="text/css" href="fixture.css" />'
     '<br><div class="entry">quay</div><br><br><div class="pos">n.</div>'
     '<ol><li>\u0631\u0635\u064a\u0641 \u0627\u0644\u0645\u064a\u0646\u0627\u0621.</li></ol>'),
]


def zstream(data):
    c = zlib.compressobj(9)
    return c.compress(data) + c.flush()


def block(data):
    """A block as the reader expects it: 4-byte type, 4-byte adler32, then zlib."""
    return struct.pack("<I", 2) + struct.pack(">I", zlib.adler32(data) & 0xFFFFFFFF) + zstream(data)


AR = ["\u0645\u0639\u0646\u0649", "\u0643\u0644\u0645\u0629", "\u062c\u0645\u0644\u0629", "\u0645\u062b\u0627\u0644",
      "\u0627\u0633\u062a\u062e\u062f\u0627\u0645", "\u062a\u0631\u062c\u0645\u0629", "\u0642\u0627\u0645\u0648\u0633", "\u0645\u062f\u062e\u0644",
      "\u0634\u0631\u062d", "\u062a\u0639\u0628\u064a\u0631", "\u0635\u064a\u063a\u0629", "\u0645\u0631\u0627\u062f\u0641"]
EN = ["meaning", "word", "sentence", "example", "usage", "entry", "dictionary", "sense", "note", "phrase"]


def big(count):
    """The same shape of file, filled with entries written for the test. Used to time a start
    against a dictionary the size of the ones the user has, without any of his data."""
    out = []
    for i in range(count):
        w = "w%06d" % i
        body = []
        for k in range(3):
            body.append(AR[(i * 7 + k * 5) % len(AR)] + " " + EN[(i * 3 + k) % len(EN)] + " " + str(i) + "-" + str(k))
        out.append((w,
            '<link rel="stylesheet" type="text/css" href="fixture.css" />'
            '<br><div class="entry">' + w + '</div><span class="Phonetic">\u02c8w\u0259d</span>'
            '<br><br><div class="pos">n.</div><ol><li>' + "\u060c ".join(body) + '.</li>'
            '<li>' + AR[i % len(AR)] + ' ' + EN[i % len(EN)] + ' ' + str(i) + '.</li></ol>'))
    return out


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "fixture.mdx"
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    entries = big(count) if count > 0 else ENTRIES
    header = ('<Dictionary GeneratedByEngineVersion="2.0" RequiredEngineVersion="2.0" '
              'Encrypted="2" RegisterBy="EMail" Format="Html" KeyCaseSensitive="No" '
              'Description="" Title="HoverDict test dictionary" Encoding="UTF-8" '
              'Compact="No" Compat="No" Left2Right="Yes" DataSourceFormat="106" StyleSheet="" />')
    hb = header.encode("utf-16-le")

    # Records: one block is enough for a fixture this size.
    chunks = []
    keys = []
    pos = 0
    for head, html in entries:
        keys.append((pos, head))
        b = html.encode("utf-8") + b"\x00"
        chunks.append(b)
        pos += len(b)
    records = b"".join(chunks)

    rec_block = block(records)
    rec_pairs = struct.pack(">QQ", len(rec_block), len(records))
    rec_area = (struct.pack(">Q", 1) +            # record block count
                struct.pack(">Q", len(keys)) +     # entry count
                struct.pack(">Q", len(rec_pairs)) +
                struct.pack(">Q", len(rec_block)) + rec_pairs + rec_block)

    kchunks = []
    for off, head in keys:
        kchunks.append(struct.pack(">Q", off) + head.encode("utf-8") + b"\x00")
    key_data = b"".join(kchunks)
    key_block = block(key_data)

    # The index region is encrypted in the real files: 8 bytes of header then bytes that are not a
    # zlib stream. The reader must rebuild the index by walking the key blocks instead.
    # The first byte is an unknown compression type on purpose: a type of 0 would hand the bytes back
    # as a plain block and the reader would accept them as a valid index.
    junk = b"\x03" + b"\x00" * 7 + bytes((i * 37 + 11) & 0xFF for i in range(120))

    body = key_block + rec_area
    info_region = junk
    blocks_size = len(key_block)
    head_fields = (struct.pack(">I", zlib.adler32(b"\x00\x00\x00\x00") & 0xFFFFFFFF) +
                   struct.pack(">Q", 1) +              # key block count
                   struct.pack(">Q", len(keys)) +      # entry count
                   struct.pack(">Q", len(key_data)) +  # decompressed key bytes
                   struct.pack(">Q", len(info_region)) +
                   struct.pack(">Q", blocks_size) +
                   b"\x00\x00\x00\x00")
    data = struct.pack(">I", len(hb)) + hb + head_fields + info_region + body
    with open(out, "wb") as f:
        f.write(data)
    print("wrote %s, %d bytes, %d entries" % (out, len(data), len(keys)))


if __name__ == "__main__":
    main()
