"""Offline USBPcap audit for the supplied little-endian microsecond captures."""
from pathlib import Path
import collections
import struct
import sys

REQUEST = bytes.fromhex("0524fa48") + bytes(29)
def checksum(p):
    return (sum(p[2:8]) & 255) ^ 0x66

def packets(path):
    b = path.read_bytes()
    o = 0
    while o < len(b):
        t, n = struct.unpack_from("<II", b, o)
        if n < 12 or o+n > len(b) or struct.unpack_from("<I",b,o+n-4)[0]!=n:
            raise ValueError(f"Bad block {path}:{o}")
        if t == 6:
            _, high, low, count, _ = struct.unpack_from("<IIIII", b, o+8)
            p = b[o+28:o+28+count]
            if len(p) >= 27:
                length = struct.unpack_from("<H",p)[0]
                if 27 <= length <= len(p):
                    yield (high*2**32+low)/1e6, p[21], p[length:]
        o += n

def status(p):
    if len(p)!=33 or p[0]!=5 or p[2:4]!=b"\xfa\x48" or p[8:11]!=b"\x01\xfb\x07" or any(p[11:]) or p[6]!=0 or p[7]>1:
        return None
    if p[1] not in (checksum(p),checksum(p[:7]+b"\0"+p[8:])):
        return None
    return int.from_bytes(p[4:6],"little")

def audit(files):
    wireless=collections.Counter()
    for f in files:
        rows=list(packets(f))
        wireless.update(r for _,ep,p in rows if ep==0x84 and (r:=status(p)) is not None)
        if f.name=="Pegasus_DPI_Startup_Readback.pcapng":
            print(f.name, "status queries",sum(ep==5 and p==REQUEST for _,ep,p in rows),
                  "validated joint events",sum(ep==0x84 and len(p)==33 and p[0]==5 and p[2:4]==b"\xfa\x49" and p[1]==checksum(p) and p[4]==0 and p[5]<6 and p[6]==1 and 1<=p[7]<=10 and not any(p[8:]) for _,ep,p in rows))
        if f.name=="Pegasus_Stage8_Reconnection_Delay.pcapng":
            disconnected=False
            motion=None
            for t,ep,p in rows:
                if ep!=0x84: continue
                r=status(p)
                if r==0: disconnected=True
                if disconnected and motion is None and len(p)==7 and p[0]==1 and any(p[2:6]): motion=t
                if disconnected and r is not None and r>0:
                    if motion is not None: print(f.name, "movement to first recovered status",round(t-motion,3),"s")
                    break
    print("Validated wireless raw counts:",sorted(wireless.items()))

if __name__=="__main__":
    files={}
    for arg in sys.argv[1:]:
        root=Path(arg)
        for p in (root.rglob("*.pcapng") if root.is_dir() else [root]):
            if p.name in files and files[p.name].read_bytes()!=p.read_bytes():
                raise ValueError(f"Conflicting capture basename: {p.name}")
            files[p.name]=p
    if not files: raise SystemExit("Usage: python audit_status_captures.py CAPTURE_DIRECTORY [OTHER_FILES_OR_DIRECTORIES]")
    audit(files.values())
