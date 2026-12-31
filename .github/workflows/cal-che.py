# One year of the play profile without each switch, and of rd1 with each one: what sets Switzerland apart.
import os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
part, parts = map(int, sys.argv[1:3])
root = os.getcwd(); bench = subprocess.check_output("find bin -name bf-bench -type f", shell=True, text=True).split()[0]
bench = os.path.join(root, bench); os.chmod(bench, 0o755)
P = "data/profiles/"
play, rd1 = open(P + "play.ron").read(), open(P + "rd1.ron").read()
head = play.split("left_out: {", 1)[0]
keys = lambda s: set(re.findall(r'"([a-z_0-9]+)"', re.sub(r"//.*", "", s.split("left_out: {", 1)[0])))
extra = sorted(keys(play) - keys(rd1))
jobs = [("play", ""), ("rd1", "")] if part == 0 else []
jobs += [x for i, x in enumerate([(p, k) for k in extra for p in ("play", "rd1")]) if i % parts == part]
os.makedirs("out", exist_ok=True)
def go(job):
    p, k = job; d = f"tmp/{p}_{k or 'whole'}"
    os.makedirs(d, exist_ok=True); env = dict(os.environ, BF_DATA_ROOT=root); args = ["--profile", p]
    if k and p == "play":
        subprocess.check_call(["cp", "-r", root + "/data", d + "/data"]); os.makedirs(d + "/assets"); os.symlink(root + "/assets/map", d + "/assets/map")
        t, n = re.subn(rf'"{k}",?', "", head); assert n == 1, (k, n)
        open(d + "/" + P + "play.ron", "w").write(t + play[len(head):]); env["BF_DATA_ROOT"] = os.path.abspath(d)
    elif k: args += ["--rule", k]
    r = subprocess.run([bench, "--game", "--threads", "1", *args, "--years", "1", "--probe", "CHE,AUT,GER,GBR@1925-1925"], cwd=d, env=env, capture_output=True, text=True)
    out = [l for l in r.stdout.splitlines() if re.match(r"probe 192|probe-plants 1925-\d\d CHE|final hash", l)]
    open(f"out/{p}_{k or 'whole'}.txt", "w").write("\n".join(out) + (f"\nEXIT {r.returncode}\n" + r.stderr[-1500:] if r.returncode else "\n"))
    subprocess.call(["rm", "-rf", d]); print(p, k, r.returncode, len(out), flush=True)
with ThreadPoolExecutor(3) as ex: list(ex.map(go, jobs))
