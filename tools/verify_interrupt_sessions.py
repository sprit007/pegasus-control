"""Offline Stage 20 mode/keyboard evidence extraction. No device access.
Usage: python tools/verify_interrupt_sessions.py <capture-directory>
Fixtures contain only two matching button records and four reports per mode.
"""
import hashlib, pathlib, struct, sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
if len(sys.argv)!=2:raise SystemExit("Supply capture directory")
CAP=pathlib.Path(sys.argv[1])
def packets(name,digest):
 p=CAP/f"Pegasus-Stage20-{name}.pcapng"; b=p.read_bytes()
 assert hashlib.sha256(b).hexdigest()==digest,(name,"capture hash mismatch")
 offset=0; identity=None; out=[]
 while offset<len(b):
  typ,n=struct.unpack_from("<II",b,offset)
  assert n>=12 and offset+n<=len(b) and struct.unpack_from("<I",b,offset+n-4)[0]==n
  d=b[offset+8:offset+n-4];offset+=n
  if typ!=6:continue
  _,hi,lo,cap,orig=struct.unpack_from("<IIIII",d);assert cap==orig
  q=d[20:20+cap]
  if len(q)<27:continue
  h,_,status,_,_,bus,dev,ep,_,length=struct.unpack_from("<HQIHBHHBBI",q);a=q[h:]
  if ep==0x80 and len(a)==18 and a[8:12]==bytes.fromhex("8a2402fa"):identity=(bus,dev)
  if not a or ep not in (5,0x84,0x81):continue
  assert identity==(bus,dev) and status==0 and len(a)==length
  out.append(((hi<<32)|lo,ep,a))
 assert identity
 return out
hold=packets("Hold-ModeVerified","2fffde58b7ab15219a8a472e3d7b7b25d56d4ffa02dbc786230e8d5cdf86a5ac")
hold_play=packets("Hold-Playback","016d8449c9c6a2ac20019f1b285b34c15d3b1203de3414535796a0f7ae17540e")
toggle=packets("Toggle-Interrupt","53238d039657788eb2ab09a5d7a22839c2658357fcfe84b1567a08a442560e2e")
modes=bytearray();play=bytearray()
for label,records,playback,flag in [("Hold",hold,hold_play,0x80),("Toggle",toggle,toggle,0x40)]:
 tx=[a for _,e,a in records if e==5 and len(a)==33 and a[3:5]==b"\x03\x02" and a[24:28]==bytes([0x91,flag,255,255])]
 assert len(tx)==1
 rx=[a for _,e,a in records if e==0x84 and len(a)==33 and a[3:5]==b"\x03\x02" and a[24:28]==bytes([0x91,flag,255,255])]
 assert rx and all(x==rx[0] for x in rx)
 for a in (tx[0],rx[0]):assert a[1]==((sum(a[2:8])&255)^0x66)
 assert any(e==0x84 and len(a)==33 and a[3:5]==b"\x46\x01" for _,e,a in records)
 assert not any(e==5 and len(a)==33 and a[3]==5 for _,e,a in records)
 modes.extend(tx[0]+rx[0])
 keyboard=[(t,a) for t,e,a in playback if e==0x81]
 assert [a.hex() for _,a in keyboard]==["0200000000000000","0200040000000000","0200000000000000","0000000000000000"]
 assert 0<keyboard[-1][0]-keyboard[-2][0]<1000000
 play.extend(b"".join(a for _,a in keyboard))
 print(label,"assignment matched; all keys up",round((keyboard[-1][0]-keyboard[-2][0])/1000,3),"ms after A release")
for name,data in [("interrupt_modes.bin",modes),("interrupt_playback.bin",play)]:
 p=ROOT/"src"/name
 if p.exists():assert p.read_bytes()==data
 else:p.write_bytes(data)
