import json, os, sys, time
BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, BASE)
from m30he.device import Device, REGIONS, READ_ONLY_REGIONS
events = []
with Device(on_event=lambda p: events.append(p[:12].hex(' '))) as d:
    t = time.time()
    snap = {"info": d.info(), "active_profile": d.active_profile(), "profiles": []}
    for p in range(4):
        prof = {}
        for name in list(REGIONS) + list(READ_ONLY_REGIONS):
            prof[name] = d.read_region(name, p)
        snap["profiles"].append(prof)
    snap["live_leds"] = d.live_leds()
    print("tempo", round(time.time() - t, 2), "s; eventos:", events)
path = f"{BASE}/backups/original-{time.strftime('%Y%m%d-%H%M%S')}.json"
import os; os.makedirs(os.path.dirname(path), exist_ok=True)
json.dump(snap, open(path, "w"))
print(path, snap["info"], "perfil ativo", snap["active_profile"])
