import os, select, time, json
fd = os.open('/dev/hidraw16', os.O_RDWR)
def send(pkt): os.write(fd, bytes([0]) + bytes(pkt) + bytes(64 - len(pkt)))
def drain():
    while select.select([fd],[],[],0)[0]: os.read(fd,64)
def rd(sub, length, addr):
    lo, hi = addr & 0xff, (addr >> 8) & 0xff
    drain()
    send([0x55, sub, 0, (lo+hi+length)&0xff, length, lo, hi])
    end=time.time()+1
    while time.time()<end:
        r,_,_=select.select([fd],[],[],end-time.time())
        if not r: break
        d=os.read(fd,64)
        if d[0]==0xAA and d[1]==sub and d[5]==lo and d[6]==hi:
            return list(d[8:8+length])
        print('  skip', d[:8].hex(' '))
    raise RuntimeError(f'timeout sub={sub} addr={addr}')
def block(sub, base, size):
    out=[]
    for a in range(base, base+size, 56):
        out += rd(sub, min(56, base+size-a), a)
    return out
data={}
data['default_keys_l0']=block(7, 0, 384)   # profile0 layer0 default 128*3
data['user_keys_l0']=block(8, 0, 384)
data['user_keys_l1']=block(8, 512, 384)
data['key_colors_p0']=block(10, 0, 384)
data['key_light_live']=block(222, 0, 384)
data['func_p0']=block(5,0,64)
import os
json.dump(data, open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dump0.json'),'w'))
dk=data['default_keys_l0']; kc=data['key_colors_p0']; kl=data['key_light_live']
for i in range(128):
    t,c1,c2=dk[3*i:3*i+3]
    col=kc[3*i:3*i+3]; live=kl[3*i:3*i+3]
    if t or any(col) or any(live):
        print(f'{i:3d} def=({t:3d},{c1:3d},{c2:3d}) user=({",".join(map(str,data["user_keys_l0"][3*i:3*i+3]))}) color={bytes(col).hex()} live={bytes(live).hex()}')
