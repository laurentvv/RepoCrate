"""Compare PasteMax and RepoCrate scanners on the same repositories.

Usage: python -I run_bench.py <pastemax-copy> <bench_scan.exe> <script.cjs> <out.json> <repo>...
"""
import json
import statistics
import subprocess
import sys

pm_dir, rc_exe, pm_script, out_path, *repos = sys.argv[1:]
RUNS = 5


def run(cmd):
    out = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace").stdout
    line = next(l for l in out.splitlines() if l.startswith('{') and '"tool"' in l)
    return json.loads(line)


report = {}
for repo in repos:
    cmds = {
        "pastemax": ["node", pm_script, pm_dir, repo],
        "repocrate": [rc_exe, repo],
    }
    res = {}
    for tool, cmd in cmds.items():
        run(cmd)  # warm-up (OS file cache)
        samples = [run(cmd) for _ in range(RUNS)]
        last = samples[-1]
        files = {f["rel"]: f for f in last["files"]}
        res[tool] = {
            "median_ms": statistics.median(s["ms"] for s in samples),
            "min_ms": min(s["ms"] for s in samples),
            "files": len(files),
            "binary": sum(f["binary"] for f in files.values()),
            "skipped": sum(f["skipped"] for f in files.values()),
            "tokens": sum(f["tokens"] for f in files.values()),
            "_map": files,
        }
    pm, rc = res["pastemax"]["_map"], res["repocrate"]["_map"]
    common = pm.keys() & rc.keys()
    token_diffs = sorted(
        ((k, pm[k]["tokens"], rc[k]["tokens"]) for k in common if pm[k]["tokens"] != rc[k]["tokens"]),
        key=lambda t: -abs(t[1] - t[2]),
    )
    report[repo] = {
        tool: {k: v for k, v in d.items() if k != "_map"} for tool, d in res.items()
    } | {
        "only_pastemax": sorted(pm.keys() - rc.keys()),
        "only_repocrate": sorted(rc.keys() - pm.keys()),
        "binary_mismatch": sorted(k for k in common if pm[k]["binary"] != rc[k]["binary"]),
        "token_diff_files": len(token_diffs),
        "token_diff_top": token_diffs[:8],
    }
    r = report[repo]
    print(f"{repo}: PM {r['pastemax']['median_ms']:.0f} ms / {r['pastemax']['files']} files | "
          f"RC {r['repocrate']['median_ms']:.0f} ms / {r['repocrate']['files']} files | "
          f"only PM {len(r['only_pastemax'])}, only RC {len(r['only_repocrate'])}, "
          f"bin mismatch {len(r['binary_mismatch'])}, token diffs {r['token_diff_files']}", flush=True)

with open(out_path, "w", encoding="utf-8") as fh:
    json.dump(report, fh, indent=1)
