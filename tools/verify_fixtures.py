"""Independent check of embedded fixture bytes. Does not run Rust or touch HID."""
import pathlib,re
src=(pathlib.Path(__file__).resolve().parents[1]/'src'/'fixtures.rs').read_text()
groups={}
for name,count,body in re.findall(r'pub const (\w+): \[Pair; (\d+)\] = \[\n(.*?)\n\];',src,re.S):
    def packet(text):return bytes(int(x.strip(),16) for x in text.split(','))
    pairs=[(packet(a),packet(b)) for a,b in re.findall(r'Pair \{ tx: \[(.*?)\], rx: \[(.*?)\] \}',body)]
    assert len(pairs)==int(count),(name,len(pairs),count)
    for a,b in pairs:
        for p in (a,b):
            assert len(p)==33 and p[0]==5 and p[2]==250 and p[1]==((sum(p[2:8])&255)^0x66),(name,p.hex())
    groups[name]=pairs
assert len(groups)==11
for name in ('WIRED','WIRELESS'):
    p=[(bytearray(a),bytearray(b)) for a,b in groups[name] if a[3] in (1,64,70)]
    assert len(p)==9
    assert [a[3] for a,b in p]==[70,1,1,64,64,64,64,64,70]
    for a,b in p:
        if a[3]==1 and a[4]==0:a[19]=b[19]=1
    if name=='WIRED':assert p==groups['WIRED_1000_PARTIAL']
for i,rgb in enumerate([(255,0,0),(0,255,0),(0,0,255),(0,255,255),(255,255,0),(255,0,255),(255,255,255)]):
    a,b=groups[f'BREATH_{i}'][0]
    assert a[25:28]==b[25:28]==bytes(rgb)
print(f'PASS: {len(groups)} fixture groups, {sum(len(v) for v in groups.values())} request/reply pairs, checksums and lengths, wired partial exact match, seven breathing RGB values.')
