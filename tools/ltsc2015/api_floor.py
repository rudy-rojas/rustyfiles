"""Which Windows functions an .exe or .dll imports that Windows 10 build 10240 (LTSC 2015) does not have.

A program that imports, by name, a function its Windows lacks does not start at all ("The procedure entry point ... could not be
located"). This reads the import table with dumpbin and looks up the Windows build each function came with, from the version
guards (`NTDDI_VERSION >= NTDDI_WIN10_RS1`, `WINVER >= 0x0605`, ...) around its declaration in the installed Windows SDK headers.

    python tools/ltsc2015/api_floor.py target/i686-pc-windows-msvc/release/rustyfiles.exe [--floor 10240]

Exit code 1 when an import is newer than the floor. Functions the headers declare without a guard count as old enough; functions
the headers do not declare at all are listed apart (as "unknown"), to be looked at by hand.
"""

import argparse
import glob
import os
import re
import subprocess
import sys

NTDDI_BUILD = {
    "NTDDI_WIN10": 10240, "NTDDI_WIN10_TH2": 10586, "NTDDI_WIN10_RS1": 14393, "NTDDI_WIN10_RS2": 15063,
    "NTDDI_WIN10_RS3": 16299, "NTDDI_WIN10_RS4": 17134, "NTDDI_WIN10_RS5": 17763, "NTDDI_WIN10_19H1": 18362,
    "NTDDI_WIN10_VB": 19041, "NTDDI_WIN10_MN": 19042, "NTDDI_WIN10_FE": 20348, "NTDDI_WIN10_CO": 22000,
    "NTDDI_WIN10_NI": 22621, "NTDDI_WIN10_CU": 22621, "NTDDI_WIN11_ZN": 22631, "NTDDI_WIN11_GA": 26100,
    "NTDDI_WIN11_GE": 26100,
}
# DLLs Windows 10 build 10240 does not have at all (the headers say nothing about where a function lives).
NEW_DLLS = {
    "icuuc.dll": 15063, "icuin.dll": 15063, "icu.dll": 18362, "dxcore.dll": 18362, "windows.ai.machinelearning.dll": 17763,
}
# winuser.h and friends mark Windows 10 1607 functions with WINVER / _WIN32_WINNT 0x0605.
HEX_BUILD = {0x0605: 14393}

DECL = re.compile(r"\b([A-Za-z_][A-Za-z0-9_]*)\s*\(")
SKIP = {"if", "while", "for", "sizeof", "return", "defined", "__declspec", "DECLSPEC_IMPORT", "_Success_", "_When_",
        "_In_reads_", "_Out_writes_", "WINAPI", "APIENTRY", "STDAPI", "STDAPI_", "WINAPI_INLINE", "__drv_preferredFunction"}


def cond_build(cond):
    best = 0
    for name in re.findall(r"NTDDI_WIN1[01]_?[A-Z0-9]*", cond):
        best = max(best, NTDDI_BUILD.get(name, 0))
    for m in re.finditer(r"(?:WINVER|_WIN32_WINNT)\s*>=\s*0x([0-9A-Fa-f]+)", cond):
        best = max(best, HEX_BUILD.get(int(m.group(1), 16), 0))
    return best


def scan_headers(sdk_include):
    first = {}  # function -> lowest build among its declarations
    for path in glob.glob(os.path.join(sdk_include, "um", "*.h")) + glob.glob(os.path.join(sdk_include, "shared", "*.h")):
        stack = []
        try:
            text = open(path, encoding="latin-1").read()
        except OSError:
            continue
        text = re.sub(r"\\\n", " ", text)
        for line in text.split("\n"):
            s = line.strip()
            if s.startswith("#"):
                d = s[1:].strip()
                if d.startswith(("if ", "if(", "ifdef", "ifndef")):
                    stack.append(cond_build(d) if d.startswith("if") and not d.startswith(("ifdef", "ifndef")) else 0)
                elif d.startswith("elif"):
                    if stack:
                        stack[-1] = cond_build(d)
                elif d.startswith("else"):
                    if stack:
                        stack[-1] = 0
                elif d.startswith("endif"):
                    if stack:
                        stack.pop()
                continue
            if "(" not in s:
                continue
            level = max(stack) if stack else 0
            for name in DECL.findall(s):
                if name in SKIP or name.startswith("_"):
                    continue
                if name not in first or level < first[name]:
                    first[name] = level
    return first


def find_dumpbin():
    vswhere = r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe"
    root = subprocess.run([vswhere, "-latest", "-products", "*", "-property", "installationPath"], capture_output=True,
                          text=True).stdout.strip()
    hits = glob.glob(os.path.join(root, "VC", "Tools", "MSVC", "*", "bin", "Hostx64", "x86", "dumpbin.exe"))
    return sorted(hits)[-1]


def sdk_include_dir():
    hits = sorted(glob.glob(r"C:\Program Files (x86)\Windows Kits\10\Include\10.*"))
    return hits[-1]


def imports(binary):
    out = subprocess.run([find_dumpbin(), "/nologo", "/imports", binary], capture_output=True, text=True).stdout
    dll, result = None, []
    for line in out.splitlines():
        m = re.match(r"^\s{4}(\S+\.(?:dll|DLL|drv))\s*$", line)
        if m:
            dll = m.group(1).lower()
            continue
        m = re.match(r"^\s+[0-9A-Fa-f]+\s+([A-Za-z_][\w@]*)\s*$", line)
        if m and dll:
            result.append((dll, m.group(1)))
        m = re.match(r"^\s+Ordinal\s+(\d+)", line)
        if m and dll:
            result.append((dll, "#" + m.group(1)))
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("binaries", nargs="+")
    ap.add_argument("--floor", type=int, default=10240)
    ap.add_argument("--unknown", action="store_true", help="also list imports the headers do not declare")
    a = ap.parse_args()
    table = scan_headers(sdk_include_dir())
    bad = 0
    for b in a.binaries:
        imps = imports(b)
        print(f"{b}: {len(imps)} imports")
        for dll in sorted({d for d, _ in imps}):
            since = NEW_DLLS.get(dll)
            if since and since > a.floor:
                print(f"  NEWER  {dll:40} {'(the whole DLL)':45} build {since}")
                bad += 1
        for dll, fn in sorted(set(imps)):
            base = re.sub(r"@\d+$", "", fn.lstrip("_"))
            for cand in (base, base[:-1] if base.endswith(("W", "A")) else None):
                if cand and cand in table:
                    if table[cand] > a.floor:
                        print(f"  NEWER  {dll:40} {fn:45} build {table[cand]}")
                        bad += 1
                    break
            else:
                if a.unknown:
                    print(f"  ?      {dll:40} {fn}")
    print("too new:", bad)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
