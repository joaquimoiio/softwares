import os, sys, select, time, glob

def find_dev():
    for d in sorted(glob.glob('/sys/class/hidraw/hidraw*')):
        ue = open(d + '/device/uevent').read()
        if '000019F5:0000FB28' in ue.upper() and 'input1' in ue:
            return '/dev/' + os.path.basename(d)
    raise SystemExit('M30 HE vendor interface not found')

dev = find_dev()
fd = os.open(dev, os.O_RDWR)

def drain():
    while select.select([fd], [], [], 0)[0]:
        print('  (stale)', os.read(fd, 64).hex(' '))

def xfer(pkt, timeout=1.0):
    drain()
    buf = bytes([0]) + bytes(pkt) + bytes(64 - len(pkt))
    os.write(fd, buf)
    t0 = time.time()
    out = []
    while time.time() - t0 < timeout:
        r, _, _ = select.select([fd], [], [], timeout)
        if not r: break
        d = os.read(fd, 64)
        out.append(d)
        break
    return out

def read_cmd(sub, length, addr=0):
    lo, hi = addr & 0xff, addr >> 8
    chk = (lo + hi + length) & 0xff
    return xfer([0x55, sub, 0, chk, length, lo, hi])

print('device', dev)
for name, pkt in [('info', [0x55, 3, 0, 32, 32]), ('base', [0x55, 4, 0, 32, 32])]:
    for r in xfer(pkt):
        print(name, r.hex(' '))
for p in range(4):
    for a in (0, 56):
        r = read_cmd(5, 56 if a == 0 else 8, 64 * p + a)
        for x in r: print(f'func p{p} a{a}', x.hex(' '))
