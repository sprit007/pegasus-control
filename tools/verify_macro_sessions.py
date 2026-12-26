"""Compare packet templates with exact original wireless macro transactions.
Offline, no HID access. Supply the capture directory to regenerate test data.
"""
import pathlib, struct, re, sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
def parse_fixture(s, name):
 section=re.search(r'pub const '+name+r': \[Pair; \d+\] = \[\n(.*?)\n\];',s,re.S)[1]
 def pkt(s):return bytes(int(x.strip(),16) for x in s.split(','))
 return [(pkt(a),pkt(b)) for a,b in re.findall(r'Pair \{ tx: \[(.*?)\], rx: \[(.*?)\] \}',section)]
def transactions(path):
 b=path.read_bytes();o=0;pnd=None;current=[];done=[]
 while o<len(b):
  t,l=struct.unpack_from('<II',b,o);d=b[o+8:o+l-4];o+=l
  if t!=6:continue
  _,_,_,cap,_=struct.unpack_from('<IIIII',d);p=d[20:20+cap]
  if len(p)<27:continue
  hl,_,_,_,_,_,_,ep,_,_=struct.unpack_from('<HQIHBHHBBI',p);a=p[hl:]
  if len(a)!=33 or a[0]!=5 or a[2]!=0xfa or a[3]==0x48:continue
  if ep==5:pnd=a
  elif ep==132 and pnd and a[2:7]==pnd[2:7]:
   if not all(x[1]==((sum(x[2:8])&255)^0x66) for x in (pnd,a)):continue
   pair=(pnd,a);pnd=None
   if pair not in current or a[3:5]!=b'\x46\x00':current.append(pair)
   if a[3:5]==b'\x46\x01':done.append(current);current=[]
 return done
A='PRESS A\nDELAY 100\nRELEASE A\nDELAY 100\nPRESS B\nDELAY 100\nRELEASE B'
B='PRESS C\nDELAY 200\nRELEASE C\nDELAY 200\nPRESS D\nDELAY 200\nRELEASE D'
CLICKS='MOUSEPRESS LEFT\nMOUSERELEASE LEFT\nMOUSEPRESS MIDDLE\nMOUSERELEASE MIDDLE\nDELAY 10\nMOUSEPRESS RIGHT\nMOUSERELEASE RIGHT\nMOUSEPRESS FORWARD\nMOUSERELEASE FORWARD\nDELAY 10\nMOUSEPRESS BACKWARD\nMOUSERELEASE BACKWARD\nDELAY 10'
MOVE='MOVE -11 0\nMOVE 22 0\nMOVE 0 -33\nMOVE 0 44\nDELAY 3000'
cases=[([A],[mode]) for mode in ('1','3','hold','toggle')]+[([B],['1']),([A,B],['1','1']),([B,A],['1','1']),([CLICKS,MOVE,A],['1','1','1'])]
def data(text):
 out=bytearray()
 for line in text.splitlines():
  a,*p=line.split()
  if a in ('PRESS','RELEASE'):out.extend((0x84 if a=='PRESS' else 4,ord(p[0])-61,0))
  elif a=='DELAY':out.extend(bytes([6])+(int(p[0])//10).to_bytes(2,'little'))
  elif a in ('MOUSEPRESS','MOUSERELEASE'):
   out.extend((0x81 if a=='MOUSEPRESS' else 1,dict(LEFT=1,RIGHT=2,MIDDLE=4,FORWARD=8,BACKWARD=16)[p[0]],0))
  elif a=='MOVE':out.extend((2,int(p[0])&255,int(p[1])&255))
  else:raise ValueError(a)
 return bytes(out).ljust(200,b'\0')
s=(ROOT/'src/fixtures.rs').read_text()
base=[(a,b) for a,b in parse_fixture(s,'WIRELESS') if a[3] in (3,64,70)]
macro=parse_fixture(s,'MACRO')
def generate(c):
 texts, modes=c
 m=[bytes.fromhex('85 00 00 00'),bytes.fromhex('84 00 00 00'),bytes.fromhex('88 00 00 00')]
 for i,mode in enumerate(modes):
  flag,loops=(0x80,65535) if mode=='hold' else (0x40,65535) if mode=='toggle' else (0,int(mode))
  m[i]=bytes([0x91,flag|i])+loops.to_bytes(2,'little')
 records=m[1]+m[0]+m[2]
 plan=[tuple(p[:20]+records+p[32:] if p[3:5]==b'\x03\x02' else p for p in pair) for pair in base]
 payload=b''.join(map(data,texts))
 pairs=[tuple(p[:8]+payload[i*20:(i+1)*20]+p[28:] for p in macro[i]) for i in range(len(texts)*10)]
 return plan[:-1]+pairs+[macro[30],plan[-1]]
expected=ROOT/'src/macro_sessions.bin'
if len(sys.argv)>1:
 path=pathlib.Path(sys.argv[1])
 captures=transactions(path/'Pegasus-Wireless-Macros.pcapng')[1:6]+transactions(path/'Pegasus-MultipleMacros.pcapng')[:2]+transactions(path/'Pegasus-MacroMouseActions.pcapng')[:1]
 assert len(captures)==8
 for i,(capture,case) in enumerate(zip(captures,cases)):
  assert generate(case)==capture,('capture mismatch',i)
 raw=b''.join(a+b for c in captures for a,b in c)
 if expected.exists():assert expected.read_bytes()==raw
 else:expected.write_bytes(raw)
else:
 raw=expected.read_bytes()
assert b''.join(a+b for c in cases for a,b in generate(c))==raw
print('PASS: eight complete macro transactions, fixed loops, hold, toggle, multiple slots, click and movement; exact TX/RX bytes.')
