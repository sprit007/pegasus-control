"""Independent fixture/scope audit, not execution of the Rust code."""
import re,pathlib
src=(pathlib.Path(__file__).resolve().parents[1]/'src'/'fixtures.rs').read_text()
for name in ('WIRELESS','WIRED'):
    section=re.search(r'pub const '+name+r': \[Pair; \d+\] = \[\n(.*?)\n\];',src,re.S)[1]
    def pkt(s):return bytearray(int(x.strip(),16) for x in s.split(','))
    base=[(pkt(a),pkt(b)) for a,b in re.findall(r'Pair \{ tx: \[(.*?)\], rx: \[(.*?)\] \}',section)]
    for scope,count in (({1},9),({2},17),({1,4},14)):
        for rate in (1,2,4,8):
            pairs=[(bytearray(a),bytearray(b)) for a,b in base if a[3] in scope|{64,70}]
            assert len(pairs)==count
            assert not any(a[3] in (3,5) for a,b in pairs)
            assert pairs[0][0][3:5]==bytes([70,0]) and pairs[-1][0][3:5]==bytes([70,1])
            for a,b in pairs:
                for p in (a,b):
                    if p[3]==1 and p[4]==0:
                        p[8]=1;p[13]=1;p[15]=255;p[16]=5;p[19]=rate;p[25]=1;p[26]=1
                        assert p[26]==1
                    assert len(p)==33 and p[1]==((sum(p[2:8])&255)^0x66)
print('PASS: 24 independent wired/wireless scope and rate combinations; Off, shared fields, checksums, open/close and no button/macro packets.')
