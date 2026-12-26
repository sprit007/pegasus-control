"""Independent comparison of baseline record bytes with the 24 captured datasets.
Does not execute Rust or touch HID."""
import re,pathlib
src=(pathlib.Path(__file__).resolve().parents[1]/'src'/'fixtures.rs').read_text()
body=re.search(r'pub const EFFECT_PARAMETER_DATA:\[\[u8;80\];24\]=\[\n(.*?)\n\];',src,re.S)[1]
def pkt(s):return bytes(int(x.strip(),16) for x in s.split(','))
expected=[pkt(x) for x in re.findall(r'\[([^\]]+)\]',body)]
assert len(expected)==24
steps=[(1,7),(2,5),(3,5),(4,7),(4,5),(6,7),(7,7),(7,5),(8,7),(8,5),(9,7),(9,5)]
for mode in ['WIRELESS','WIRED']:
 body=re.search(r'pub const '+mode+r': \[Pair; \d+\] = \[\n(.*?)\n\];',src,re.S)[1]
 pairs=[(pkt(a),pkt(b)) for a,b in re.findall(r'Pair \{ tx: \[(.*?)\], rx: \[(.*?)\] \}',body)]
 d=bytearray(b''.join(a[8:8+a[6]] for a,b in pairs if a[3]==4 and a[4] in (0,24,48,72)))
 d[9:12]=bytes([0,255,0]);d[17:20]=bytes([255,0,0])
 i=0
 for record,byte in steps:
  for value in [1,3 if byte==7 else 5]:
   d[record*8+byte]=value
   assert d==expected[i],(mode,i)
   i+=1
print('PASS: all 24 × 80-byte captured lighting snapshots match, for both wired and wireless baseline records.')
