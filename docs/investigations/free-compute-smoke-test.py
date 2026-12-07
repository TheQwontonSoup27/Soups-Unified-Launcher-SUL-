"""SUL GPU smoke test (Ch. 18 section 18.8, "GPU"; decisions 0022 and 0023).

What it answers, in plain words, on the owner's Windows PC and on a free notebook (Kaggle or Colab) with a GPU switched on:
  1. Which machine is this (GPU, video memory free right now, CPU, RAM, disk)?
  2. Can hand-written GPU code ("PTX", the text form that NVIDIA's normal graphics driver compiles when it loads it) be
     loaded and run with no CUDA toolkit and no compiler? That is the route Soup Tensor's first GPU backend would use.
  3. How fast does the GPU move data (measured GB/s, against the card's rated figure)? Decoding a language model is limited
     by exactly this number, so it is the number the Soup Models plan (Ch. 19) is sized with.
  4. Does a download from the internet work (pip, a web address)?

How to run it on the owner's PC (Windows):
  - Install Python 3 from python.org once (tick "Add python.exe to PATH"). Nothing else: no CUDA toolkit, no packages.
  - Open a Command Prompt in the folder that holds this file and type:  python free-compute-smoke-test.py
  - It prints its answers and also writes them to smoke-result.txt beside the file. Copy that text back to the owner's
    Claude session. It changes nothing, installs nothing, and uses about 256 MiB of video memory for a few seconds.
  - Run it twice if you can: once with nothing else open, once with a game running in the background. The second run shows
    how much video memory and how much speed is left to the AI beside a game.
How to run it on Kaggle or Colab: new notebook, turn on a GPU (Kaggle: Settings > Accelerator > GPU; Colab: Runtime >
Change runtime type > T4 GPU), paste this whole file into one cell and run it.

Honest limits: the author's machine has no GPU. Checked here: the PTX text assembles with NVIDIA's own `ptxas` for two GPU
generations, the file compiles, and the "no GPU" path ran on Linux. NOT checked: any run on a real GPU, and the Windows
branches (memory and CPU name on Windows). If a step fails the message names the step; that result is useful too.
"""
import ctypes, os, platform, shutil, subprocess, sys, tempfile, time
from array import array

# A tiny GPU function in PTX: data[i] = data[i] + 1.0 for i < n.
PTX = r"""
.version 7.0
.target sm_50
.address_size 64

.visible .entry add_one(
    .param .u64 data,
    .param .u32 n
)
{
    .reg .pred %p<2>;
    .reg .b32 %r<6>;
    .reg .b64 %rd<5>;
    .reg .f32 %f<3>;

    ld.param.u64 %rd1, [data];
    ld.param.u32 %r1, [n];
    mov.u32 %r2, %ctaid.x;
    mov.u32 %r3, %ntid.x;
    mov.u32 %r4, %tid.x;
    mad.lo.s32 %r5, %r2, %r3, %r4;
    setp.ge.s32 %p1, %r5, %r1;
    @%p1 bra DONE;
    cvta.to.global.u64 %rd2, %rd1;
    mul.wide.s32 %rd3, %r5, 4;
    add.s64 %rd4, %rd2, %rd3;
    ld.global.f32 %f1, [%rd4];
    add.f32 %f2, %f1, 0f3F800000;
    st.global.f32 [%rd4], %f2;
DONE:
    ret;
}
"""

LINES = []


def out(*parts):
    text = " ".join(str(p) for p in parts)
    print(text)
    LINES.append(text)


def section(title):
    out("\n=== " + title + " ===")


def run(args):
    try:
        return subprocess.run(args, capture_output=True, text=True, timeout=60).stdout.strip()
    except Exception as e:  # noqa: BLE001
        return f"(could not run: {e})"


def cpu_name():
    try:
        if sys.platform == "win32":
            import winreg  # standard library, Windows only
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as k:
                return winreg.QueryValueEx(k, "ProcessorNameString")[0].strip()
        with open("/proc/cpuinfo") as f:
            for line in f:
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
    except Exception as e:  # noqa: BLE001
        return f"(unknown: {e})"
    return platform.processor() or "(unknown)"


def ram_gib():
    try:
        if sys.platform == "win32":
            class MEMORYSTATUSEX(ctypes.Structure):
                _fields_ = [("dwLength", ctypes.c_ulong), ("dwMemoryLoad", ctypes.c_ulong),
                            ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                            ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                            ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                            ("sullAvailExtendedVirtual", ctypes.c_ulonglong)]
            st = MEMORYSTATUSEX()
            st.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(st))
            return f"{st.ullTotalPhys / 2**30:.1f} GiB total, {st.ullAvailPhys / 2**30:.1f} GiB free now"
        with open("/proc/meminfo") as f:
            info = {l.split(":")[0]: int(l.split()[1]) for l in f if ":" in l}
        return f"{info['MemTotal'] / 2**20:.1f} GiB total, {info.get('MemAvailable', 0) / 2**20:.1f} GiB free now"
    except Exception as e:  # noqa: BLE001
        return f"(unknown: {e})"


def where():
    if os.path.isdir("/kaggle"):
        return "Kaggle"
    if "google.colab" in sys.modules or os.path.isdir("/content"):
        return "Colab"
    return "Windows PC" if sys.platform == "win32" else "Linux machine"


results = {}

section("1. The machine")
out("started (UTC):", time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime()))
out("where:", where(), "| python:", sys.version.split()[0], "| os:", platform.platform())
out("cpu:", cpu_name(), "|", os.cpu_count(), "logical cores")
out("ram:", ram_gib())
total, used, free = shutil.disk_usage(".")
out(f"disk (this folder): total {total / 1e9:.0f} GB, free {free / 1e9:.0f} GB")
smi = shutil.which("nvidia-smi") or (r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe" if sys.platform == "win32" else "nvidia-smi")
out("gpu (nvidia-smi):", run([smi, "--query-gpu=name,memory.total,memory.used,driver_version", "--format=csv,noheader"])
    or "(nvidia-smi shows nothing: is a GPU switched on / is the NVIDIA driver installed?)")
out("CUDA toolkit compiler (nvcc) installed:", "yes" if shutil.which("nvcc") else "no (not needed)")

section("2. Hand-written GPU code (PTX) through the driver, no toolkit")
GBS = None
try:
    cuda = ctypes.CDLL("nvcuda.dll" if sys.platform == "win32" else "libcuda.so.1")
except OSError as e:
    out("RESULT ptx: NOT RUN (no NVIDIA driver library found:", e, ")")
    results["ptx"] = "not run (no driver)"
else:
    def check(code, what):
        if code != 0:
            raise RuntimeError(f"{what} failed with CUDA error code {code}")

    try:
        check(cuda.cuInit(0), "cuInit")
        dev, ctx, mod, fn = ctypes.c_int(), ctypes.c_void_p(), ctypes.c_void_p(), ctypes.c_void_p()
        check(cuda.cuDeviceGet(ctypes.byref(dev), 0), "cuDeviceGet")
        name = ctypes.create_string_buffer(128)
        check(cuda.cuDeviceGetName(name, 128, dev), "cuDeviceGetName")

        def attr(a):
            v = ctypes.c_int()
            check(cuda.cuDeviceGetAttribute(ctypes.byref(v), a, dev), f"cuDeviceGetAttribute({a})")
            return v.value

        major, minor, mem_khz, bus_bits = attr(75), attr(76), attr(36), attr(37)
        rated = 2 * mem_khz * 1000 * bus_bits / 8 / 1e9  # double-data-rate memory: two transfers per clock
        out(f"device 0: {name.value.decode()} | compute capability {major}.{minor} | memory clock {mem_khz / 1000:.0f} MHz, "
            f"bus {bus_bits} bit -> rated about {rated:.0f} GB/s")
        check(cuda.cuDevicePrimaryCtxRetain(ctypes.byref(ctx), dev), "cuDevicePrimaryCtxRetain")
        check(cuda.cuCtxSetCurrent(ctx), "cuCtxSetCurrent")
        vram_free, vram_total = ctypes.c_size_t(), ctypes.c_size_t()
        check(cuda.cuMemGetInfo_v2(ctypes.byref(vram_free), ctypes.byref(vram_total)), "cuMemGetInfo")
        out(f"video memory right now: {vram_free.value / 2**20:.0f} MiB free of {vram_total.value / 2**20:.0f} MiB "
            f"(the rest is used by Windows, other programs and any game)")
        results["vram_free_mib"] = round(vram_free.value / 2**20)

        t0 = time.time()
        check(cuda.cuModuleLoadData(ctypes.byref(mod), ctypes.c_char_p(PTX.encode() + b"\0")),
              "cuModuleLoadData (the driver compiles the PTX here)")
        out(f"driver compiled the PTX in {1000 * (time.time() - t0):.1f} ms")
        check(cuda.cuModuleGetFunction(ctypes.byref(fn), mod, b"add_one"), "cuModuleGetFunction")

        def launch(dptr_value, n):
            arg_ptr, arg_n = ctypes.c_uint64(dptr_value), ctypes.c_int(n)
            params = (ctypes.c_void_p * 2)(ctypes.addressof(arg_ptr), ctypes.addressof(arg_n))
            block = 256
            check(cuda.cuLaunchKernel(fn, (n + block - 1) // block, 1, 1, block, 1, 1, 0, None, params, None), "cuLaunchKernel")

        # (a) correctness: 1,048,576 ones, add one on the GPU, expect twos
        n = 1 << 20
        host = array("f", [1.0]) * n
        addr, _ = host.buffer_info()
        dptr = ctypes.c_uint64()
        nbytes = ctypes.c_size_t(4 * n)
        check(cuda.cuMemAlloc_v2(ctypes.byref(dptr), nbytes), "cuMemAlloc")
        check(cuda.cuMemcpyHtoD_v2(dptr, ctypes.c_void_p(addr), nbytes), "cuMemcpyHtoD")
        launch(dptr.value, n)
        check(cuda.cuCtxSynchronize(), "cuCtxSynchronize")
        check(cuda.cuMemcpyDtoH_v2(ctypes.c_void_p(addr), dptr, nbytes), "cuMemcpyDtoH")
        wrong = sum(1 for i in range(0, n, 997) if host[i] != 2.0)
        check(cuda.cuMemFree_v2(dptr), "cuMemFree")
        if wrong == 0:
            out("RESULT ptx: OK (hand-written PTX loaded, ran and gave the right answer)")
            results["ptx"] = "OK"
        else:
            out(f"RESULT ptx: WRONG ANSWER in {wrong} sampled places")
            results["ptx"] = "wrong answer"

        # (b) speed: stream 256 MiB through the GPU's memory 20 times (read 4 bytes + write 4 bytes per number)
        if results["ptx"] == "OK":
            m = 1 << 26  # 67,108,864 numbers = 256 MiB
            bytes_m = ctypes.c_size_t(4 * m)
            big = ctypes.c_uint64()
            check(cuda.cuMemAlloc_v2(ctypes.byref(big), bytes_m), "cuMemAlloc (256 MiB)")
            check(cuda.cuMemsetD32_v2(big, 0, ctypes.c_size_t(m)), "cuMemsetD32")
            launch(big.value, m)  # warm-up
            check(cuda.cuCtxSynchronize(), "cuCtxSynchronize")
            iters = 20
            t0 = time.perf_counter()
            for _ in range(iters):
                launch(big.value, m)
            check(cuda.cuCtxSynchronize(), "cuCtxSynchronize")
            dt = time.perf_counter() - t0
            probe = array("f", [0.0]) * 4096
            check(cuda.cuMemcpyDtoH_v2(ctypes.c_void_p(probe.buffer_info()[0]), big, ctypes.c_size_t(4 * 4096)), "cuMemcpyDtoH")
            ok = all(v == iters + 1 for v in probe)
            check(cuda.cuMemFree_v2(big), "cuMemFree")
            GBS = 8 * m * iters / dt / 1e9
            out(f"RESULT bandwidth: {GBS:.0f} GB/s measured ({100 * GBS / rated:.0f}% of the rated {rated:.0f} GB/s); "
                f"data check {'OK' if ok else 'WRONG'}; {iters} passes took {dt * 1000:.0f} ms")
            results["bandwidth_gbs"] = round(GBS)
    except Exception as e:  # noqa: BLE001
        out("RESULT ptx: FAILED:", e)
        results.setdefault("ptx", f"failed: {e}")

section("3. The internet from this machine")
tmp = tempfile.mkdtemp()
out("pip reachable:", run([sys.executable, "-m", "pip", "download", "--no-deps", "-q", "-d", tmp, "tqdm"]) or "yes (tqdm downloaded)")
try:
    import urllib.request
    out("a web address (huggingface.co):", urllib.request.urlopen("https://huggingface.co", timeout=15).status)
except Exception as e:  # noqa: BLE001
    out("a web address (huggingface.co): failed:", e)

section("Summary (copy this block back)")
out("where:", where(), "| ptx:", results.get("ptx"), "| bandwidth GB/s:", results.get("bandwidth_gbs"),
    "| free video memory MiB:", results.get("vram_free_mib"))
out("finished (UTC):", time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime()))
if where() in ("Kaggle", "Colab"):
    out("Also tell us: the GPU hours left this week shown in the notebook's side panel, and how long the session ran.")
else:
    out("Also tell us: what (if anything) was running in the background, e.g. which game.")
try:
    with open("smoke-result.txt", "w", encoding="utf-8") as f:
        f.write("\n".join(LINES) + "\n")
    print("\n(also saved to smoke-result.txt in this folder)")
except Exception as e:  # noqa: BLE001
    print("\n(could not save smoke-result.txt:", e, ")")
