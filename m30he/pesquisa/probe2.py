import os, select, time
fd = os.open('/dev/hidraw16', os.O_RDWR)
def send(pkt):
    os.write(fd, bytes([0]) + bytes(pkt) + bytes(64 - len(pkt)))
def collect(t=0.6):
    out=[]; end=time.time()+t
    while True:
        rem=end-time.time()
        if rem<=0: break
        r,_,_=select.select([fd],[],[],rem)
        if not r: break
        out.append(os.read(fd,64))
    return out
def rd(sub, length, addr):
    lo, hi = addr & 0xff, addr >> 8
    send([0x55, sub, 0, (lo+hi+length)&0xff, length, lo, hi])
    return collect()
collect(0.3)
for i in range(3):
    for r in rd(5, 56, 0): print('p0 a0 try', i, r[:40].hex(' '))
for r in rd(5, 56, 64): print('p1', r[:40].hex(' '))
for r in rd(4, 32, 0): print('base', r[:20].hex(' '))
