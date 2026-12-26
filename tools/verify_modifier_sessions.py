"""Offline exact check of Stage 16's three upload and three playback traces.
Usage: python tools/verify_modifier_sessions.py <capture-directory>
This tool never opens HID. Existing fixtures are not overwritten.
"""
import hashlib, pathlib, struct, sys, runpy
ROOT=pathlib.Path(__file__).resolve().parents[1]
argv=sys.argv[:]
if len(argv)!=2:raise SystemExit("Supply capture directory")
sys.argv=[str(ROOT/'tools/verify_macro_sessions.py')]
old=runpy.run_path(sys.argv[0])
sys.argv=argv
CAP=pathlib.Path(argv[1])
CASES=[
 ("ChordTest","ChordPlayback","84 e0 00 84 04 00 84 07 00 04 07 00 06 01 00 04 04 00 04 e0 00 06 01 00",
  ["01 00 00 00 00 00 00 00","01 00 04 00 00 00 00 00","01 00 04 07 00 00 00 00","01 00 04 00 00 00 00 00","01 00 00 00 00 00 00 00","00 00 00 00 00 00 00 00"]),
 ("Modifiers","ModifiersPlayback","84 e1 00 04 e1 00 84 e2 00 04 e2 00 06 01 00 84 e5 00 04 e5 00 84 e6 00 04 e6 00 06 01 00 84 e3 00 04 e3 00 06 01 00",
  [bytes([v])+bytes(7) for v in [2,0,4,0,32,0,64,0,8,0]]),
 ("RightModifiers","RightModifiersPlayback","84 e4 00 04 e4 00 84 e7 00 04 e7 00 06 01 00 06 01 00",
  [bytes([v])+bytes(7) for v in [16,0,128,0]])
]
def packets(name):
 p=CAP/f"Pegasus-Wireless-Macro-{name}.pcapng"
 b=p.read_bytes();off=0;index=0;identity=False
 print(p.name,hashlib.sha256(b).hexdigest())
 result=[]
 while off<len(b):
  t,n=struct.unpack_from("<II",b,off);assert n>=12 and off+n<=len(b)
  assert struct.unpack_from("<I",b,off+n-4)[0]==n
  d=b[off+8:off+n-4];off+=n
  if t!=6:continue
  index+=1
  _,hi,lo,cap,orig=struct.unpack_from("<IIIII",d);assert cap==orig
  q=d[20:20+cap]
  if len(q)<27:continue
  h,_,status,_,_,bus,dev,ep,_,length=struct.unpack_from("<HQIHBHHBBI",q)
  a=q[h:]
  if ep==0x80 and len(a)==18 and a[8:12]==bytes.fromhex("8a 24 02 fa"):
   identity=True
  if not a or ep not in (0x05,0x84,0x81):continue
  assert identity and status==0 and len(a)==length
  result.append((index,ep,a))
 assert identity
 return result
uploads=bytearray();playback=bytearray()
for upload,play,data,states in CASES:
 payload=bytes.fromhex(data).ljust(200,b"\0")
 pairs=[];pending=None
 for i,ep,a in packets(upload):
  if len(a)!=33 or a[3]==0x48:continue
  assert a[:1]==b"\x05" and a[2]==0xfa and a[1]==((sum(a[2:8])&255)^0x66)
  if ep==5:
   if pending:assert a==pending and a[3:5]==b"\x46\x00"
   pending=a
  else:
   assert ep==0x84 and pending and a[2:7]==pending[2:7]
   pairs.append((pending,a));pending=None
 assert pending is None
 scoped=[p for p in pairs if p[0][3] in (3,5,0x40,0x46)]
 expected=[]
 for pair in old["generate"](([old["A"]],["1"])):
  x=pair[0]
  if x[3]==5 and x[4:6]!=b"\xff\x0f":
   offset=int.from_bytes(x[4:6],"little")
   pair=tuple(q[:8]+payload[offset:offset+20]+q[28:] for q in pair)
  expected.append(pair)
 assert scoped==expected and len(scoped)==25
 uploads.extend(b"".join(x+y for x,y in scoped))
 states=[bytes.fromhex(s) if isinstance(s,str) else s for s in states]
 actual=[a for _,ep,a in packets(play) if ep==0x81]
 assert actual==states
 playback.extend(b"".join(actual))
 print("PASS",upload,"25 TX/RX pairs;",len(actual),"exact keyboard reports")
for filename,data in [("modifier_sessions.bin",uploads),("modifier_playback.bin",playback)]:
 p=ROOT/"src"/filename
 if p.exists():assert p.read_bytes()==data
 else:p.write_bytes(data)
print("All three exact upload and playback traces verified.")
