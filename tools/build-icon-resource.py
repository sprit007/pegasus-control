"""Pack the checked-in multi-size ICO into a Win32 .res file (no image edits).

Resource group 101 and individual RT_ICON entries. The resource format is
architecture independent; MSVC links it directly. No resource compiler or
third-party Python packages are needed for normal application builds.
"""
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parent.parent
source = ROOT / "assets" / "pegasus-control.ico"
destination = ROOT / "assets" / "pegasus-control.res"
ico = source.read_bytes()
reserved, kind, count = struct.unpack_from("<HHH", ico)
assert (reserved, kind) == (0, 1) and 1 <= count <= 32

def record(type_id, name_id, data, flags=0x1030, language=0x0409):
    # DWORD DataSize, HeaderSize, ordinal Type/Name, DataVersion,
    # MemoryFlags, LanguageId, Version, Characteristics.
    h = struct.pack("<IIHHHHIHHII", len(data), 32, 0xffff, type_id,
                    0xffff, name_id, 0, flags, language, 0, 0)
    return h + data + b"\0" * ((-len(data)) % 4)

result = bytearray(record(0, 0, b"", 0, 0))
group = bytearray(struct.pack("<HHH", 0, 1, count))
sizes = []
for i in range(count):
    w, h, colours, zero, planes, depth, length, offset = struct.unpack_from("<BBBBHHII", ico, 6 + i * 16)
    assert zero == 0 and length > 0 and offset >= 6+16*count and offset + length <= len(ico)
    data = ico[offset:offset+length]
    # PNG-encoded large icon or BITMAPINFOHEADER-encoded icon.
    assert data.startswith(b"\x89PNG\r\n\x1a\n") or struct.unpack_from("<I", data)[0] >= 40
    ident = i + 1
    result += record(3, ident, data)
    group += struct.pack("<BBBBHHIH", w, h, colours, 0, planes, depth, length, ident)
    sizes.append((w or 256, h or 256))
result += record(14, 101, group)
assert {16,20,24,32,48,64,128,256}.issubset({w for w,h in sizes if w==h})
destination.write_bytes(result)
# Verify every group entry references byte-identical icon data in .res.
pos = 0
records = {}
while pos < len(result):
    n, head, marker, ty, marker2, name, ver, flags, lang, _, _ = struct.unpack_from("<IIHHHHIHHII", result, pos)
    assert head == 32 and marker == marker2 == 0xffff
    records[ty,name] = result[pos+head:pos+head+n]
    pos += head + ((n+3)&~3)
assert pos == len(result) and records[14,101] == group
for i in range(count):
    *_, n, offset = struct.unpack_from("<BBBBHHII", ico, 6+i*16)
    assert records[3,i+1] == ico[offset:offset+n]
print("Verified icon sizes:", sizes, "resource bytes:",len(result))


# Attach separate VERSIONINFO descriptions to the exact same icon resources.
# These affect Windows display names, not Cargo target names or tray handoff.
def align4(data):
    return data + b"\0" * ((-len(data)) % 4)

def wide(text):
    return (text + "\0").encode("utf-16-le")

def version_block(key, value=b"", text=False, children=()):
    value_length = len(value) // 2 if text else len(value)
    prefix = align4(struct.pack("<HHH", 0, value_length, int(text)) + wide(key))
    body = prefix + value
    if children:
        body = align4(body) + b"".join(align4(child) for child in children)
    return struct.pack("<H", len(body)) + body[2:]

def version_resource(binary, description):
    version = "0.36.19"
    major, minor, patch = map(int, version.split("."))
    ms, ls = major << 16 | minor, patch << 16
    fixed = struct.pack("<13I", 0xFEEF04BD, 0x00010000, ms, ls, ms, ls,
                        0x3F, 0, 0x00040004, 1, 0, 0, 0)
    fields = {
        "FileDescription": description,
        "ProductName": "Pegasus Control",
        "FileVersion": version,
        "ProductVersion": version,
        "InternalName": binary,
        "OriginalFilename": binary + ".exe",
    }
    strings = version_block("StringFileInfo", text=True, children=[
        version_block("040904B0", text=True, children=[
            version_block(k, wide(v), text=True) for k, v in fields.items()
        ])
    ])
    translation = version_block("VarFileInfo", text=True, children=[
        version_block("Translation", struct.pack("<HH", 0x0409, 1200))
    ])
    version_info = version_block("VS_VERSION_INFO", fixed, children=[strings, translation])
    return record(16, 1, version_info, flags=0x0030)

for binary, description in [
    ("pegasus-control-modern", "Pegasus Control"),
    ("pegasus-control-tray", "Pegasus Control (Background)"),
]:
    out = ROOT / "assets" / (binary + ".res")
    out.write_bytes(result + version_resource(binary, description))
    assert out.read_bytes()[:len(result)] == result
    print("Created", out.name, "with description", description)
