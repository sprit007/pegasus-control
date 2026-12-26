"""Audit button mapping bytes and scope against all supported capture cases.
Optional --captures path compares the complete group-03 transaction to captures.
"""
import re, pathlib, struct, sys
root=pathlib.Path(__file__).resolve().parents[1]
src=(root/'src/fixtures.rs').read_text()
def pkt(s):return bytes(int(x.strip(),16) for x in s.split(','))
section=re.search(r'pub const WIRELESS: \[Pair; \d+\] = \[\n(.*?)\n\];',src,re.S)[1]
base=[(pkt(a),pkt(b)) for a,b in re.findall(r'Pair \{ tx: \[(.*?)\], rx: \[(.*?)\] \}',section) if pkt(a)[3] in (3,64,70)]
assert len(base)==14
codes={n:pkt(a) for n,a in re.findall(r'\("([^"]+)", \[(.*?)\]\)',src)}
cases=[('Back','Forward','Middle'),('Cut','Copy','Paste'),('Select All','Find','New'),('Print','Save','Switch Window'),('Close Window','My Computer','Run'),('Show Desktop','Lock PC','Browser Home'),('Browser Backward','Browser Forward','Browser Stop'),('Browser Refresh','Browser Search','Browser Favorite'),('Mail','Boss Key','Play/Pause'),('Stop','Previous Track','Next Track'),('Volume Up','Volume Down','Mute'),('Media Player','DPI +','DPI -'),('Rate Switch','Rate +','Rate -'),('LED Mode Switch','Button Off','DPI Switch'),('Forward','Back','DPI Switch')]
expected=['850000008400000083000000','8f0106008f011b008f011900','8f0109008f0104008f011100','8f0116008f0113008f042b00','8f0808008f043d008f081500','8f080f008f0807008e012302','8e0125028e0124028e012602','8e0121028e0127028e012a02','8f0810008e018a018e01cd00','8e01b6008e01b7008e01b500','8e01ea008e01e9008e01e200','8a0000008e01830189000000','970000009701000098000000','000000009b08000088000000','840000008500000088000000','900005009000040090000900','8f0205008f0104008f040600','8f0505008f0304008f070600','9982030a9981030a9984030a','998103149981050a99810514']
for (front,rear,dpi),exp in zip(cases,expected):assert (codes[rear]+codes[front]+codes[dpi]).hex()==exp
if len(sys.argv)>1:
 def capture(f):
  b=f.read_bytes();o=0;pnd=None;current=[];done=[]
  while o<len(b):
   t,l=struct.unpack_from('<II',b,o);d=b[o+8:o+l-4];o+=l
   if t!=6:continue
   _,_,_,cap,_=struct.unpack_from('<IIIII',d);p=d[20:20+cap]
   if len(p)<27:continue
   hl,_,_,_,_,_,_,ep,_,_=struct.unpack_from('<HQIHBHHBBI',p);a=p[hl:]
   if len(a)!=33 or a[0]!=5 or a[2]!=0xfa or a[3]==0x48:continue
   if ep==5:pnd=a
   elif ep==132 and pnd and a[2:7]==pnd[2:7]:
    if all(x[1]==((sum(x[2:8])&255)^0x66) for x in (pnd,a)):current.append((pnd,a))
    pnd=None
    if a[3:5]==b'\x46\x01':done.append(current);current=[]
  return done
 path=pathlib.Path(sys.argv[1])
 captures=capture(path/'Pegasus-Wireless-ButtonMappings.pcapng')+capture(path/'Pegasus-Wireless-AdvancedKeys.pcapng')[:5]
 assert len(captures)==20
 for exp,frames in zip(expected,captures):
  pairs=[(a,b) for a,b in frames if a[3] in (3,64,70)]
  assert len(pairs)==14
  simulated=[tuple(p[:20]+bytes.fromhex(exp)+p[32:] if p[3:5]==b'\x03\x02' else p for p in pair) for pair in base]
  assert pairs==simulated,[(i,x[0].hex(),y[0].hex(),x[1].hex(),y[1].hex()) for i,(x,y) in enumerate(zip(pairs,simulated)) if x!=y]
 print('PASS: all 20 complete 14-pair transactions match the source captures.')
print('PASS: button mapping fixture and group scope.')
