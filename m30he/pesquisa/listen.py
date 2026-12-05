import os, select, time, sys
fd = os.open('/dev/hidraw16', os.O_RDONLY)
t0=time.time(); dur=float(sys.argv[1]) if len(sys.argv)>1 else 8
while time.time()-t0<dur:
    r,_,_=select.select([fd],[],[],0.5)
    if r: print(f'{time.time()-t0:6.2f}', os.read(fd,64)[:16].hex(' '))
