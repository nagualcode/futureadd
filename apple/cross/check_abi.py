#!/usr/bin/env python3
"""Checks the numbers in include/abi.h against the objc2-* bindings.

    python3 apple/cross/check_abi.py <folder with objc2-audio-toolbox-0.3.2 and friends>
"""
import re
import subprocess
import sys
from pathlib import Path

here = Path(__file__).parent
rs = "\n".join(p.read_text() for p in Path(sys.argv[1]).rglob("generated/*.rs"))
h = (here / "include/abi.h").read_text()
names = sorted(set(re.findall(r"\bk[A-Z]\w+(?= =|\s\()", h)))
want = {}
for n in names:
    m = re.search(rf"pub const {n}: \w+\s*=\s*([^;]+);", rs) or re.search(rf'doc\(alias = "{n}"\)\]\s*(?:pub )?const \w+(?:: Self)? = (?:Self\()?([^;)]+)', rs)
    if m and re.fullmatch(r"[\s0-9a-fxA-F<\-]+", m[1]):
        want[n] = eval(m[1])
src = '#include "abi.h"\n#include <stdio.h>\nint main(void){\n' + "".join(f'printf("%s %lld\\n","{n}",(long long)({n}));\n' for n in names if n not in ("kCFAllocatorDefault",)) + "}"
exe = "/tmp/abi_check"
subprocess.run(["cc", "-x", "c", "-", "-I", here / "include", "-o", exe], input=src.encode(), check=True)
bad = 0
for line in subprocess.check_output(exe, text=True).splitlines():
    n, v = line.split()
    if n not in want:
        print("not in the bindings, by hand:", n, v)
    elif want[n] != int(v):
        bad += 1
        print("WRONG", n, v, "should be", want[n])
print(len(want), "checked,", bad, "wrong")
sys.exit(bad)
