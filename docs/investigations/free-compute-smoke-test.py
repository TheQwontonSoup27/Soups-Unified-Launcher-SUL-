"""SUL free-compute smoke test (Ch. 18 section 18.8, "GPU", and decision 0022).

What it answers, in plain words, on a free notebook (Kaggle or Colab) with a GPU switched on:
  1. Which machine did we get (GPU, CPU cores, RAM, disk)?
  2. Can a notebook load and run hand-written GPU code ("PTX", the text form NVIDIA's driver compiles when it loads it),
     with no CUDA toolkit and no compiler? That is the route Soup Tensor's first GPU backend would use.
  3. Does a download from the internet work (pip, a web address)?
How to run it: open a new notebook, turn on a GPU (Kaggle: Settings > Accelerator > GPU T4 x2 or P100; Colab: Runtime >
Change runtime type > T4 GPU), paste this whole file into one cell and run it. Copy everything it prints back to the owner's
Claude session. It changes nothing on your account and needs no sign-in beyond the notebook itself.

Not tested on a real GPU by the author (the author's machine has none): the PTX text was checked with NVIDIA's `ptxas`
assembler, and the "no GPU" path of this script was run. If a step fails, the message says which step; that is useful too.
"""
import ctypes, os, platform, shutil, subprocess, sys, time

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


def run(cmd):
    try:
        return subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=60).stdout.strip()
    except Exception as e:  # noqa: BLE001
        return f"(could not run: {e})"


def section(title):
    print("\n=== " + title + " ===")


results = {}

section("1. The machine")
print("started (UTC):", time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime()))
print("python:", sys.version.split()[0], "| os:", platform.platform())
print("cpu cores:", os.cpu_count())
print("cpu model:", run("grep -m1 'model name' /proc/cpuinfo | cut -d: -f2"))
print("ram:", run("grep MemTotal /proc/meminfo"))
total, used, free = shutil.disk_usage("/kaggle/working" if os.path.isdir("/kaggle/working") else ".")
print(f"disk (working folder): total {total / 1e9:.0f} GB, free {free / 1e9:.0f} GB")
print("where:", "Kaggle" if os.path.isdir("/kaggle") else ("Colab" if "google.colab" in sys.modules or os.path.isdir("/content") else "unknown"))
print("gpu:", run("nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader") or "(nvidia-smi shows nothing: is a GPU switched on?)")
print("CUDA toolkit compiler (nvcc) installed:", "yes" if shutil.which("nvcc") else "no (we do not need it)")

section("2. Hand-written GPU code (PTX) through the driver, no toolkit")
try:
    cuda = ctypes.CDLL("libcuda.so.1")
except OSError as e:
    print("RESULT ptx: NOT RUN (no NVIDIA driver library found:", e, ")")
    results["ptx"] = "not run (no driver)"
else:
    def check(code, what):
        if code != 0:
            raise RuntimeError(f"{what} failed with CUDA error code {code}")

    try:
        check(cuda.cuInit(0), "cuInit")
        dev, ctx, mod, fn, dptr = ctypes.c_int(), ctypes.c_void_p(), ctypes.c_void_p(), ctypes.c_void_p(), ctypes.c_uint64()
        check(cuda.cuDeviceGet(ctypes.byref(dev), 0), "cuDeviceGet")
        check(cuda.cuDevicePrimaryCtxRetain(ctypes.byref(ctx), dev), "cuDevicePrimaryCtxRetain")
        check(cuda.cuCtxSetCurrent(ctx), "cuCtxSetCurrent")
        t0 = time.time()
        check(cuda.cuModuleLoadData(ctypes.byref(mod), ctypes.c_char_p(PTX.encode() + b"\0")), "cuModuleLoadData (the driver compiles the PTX here)")
        print(f"driver compiled the PTX in {1000 * (time.time() - t0):.1f} ms")
        check(cuda.cuModuleGetFunction(ctypes.byref(fn), mod, b"add_one"), "cuModuleGetFunction")
        n = 1 << 20
        host = (ctypes.c_float * n)(*([1.0] * n))
        nbytes = ctypes.c_size_t(4 * n)
        check(cuda.cuMemAlloc_v2(ctypes.byref(dptr), nbytes), "cuMemAlloc")
        check(cuda.cuMemcpyHtoD_v2(dptr, host, nbytes), "cuMemcpyHtoD")
        arg_ptr, arg_n = ctypes.c_uint64(dptr.value), ctypes.c_int(n)
        params = (ctypes.c_void_p * 2)(ctypes.addressof(arg_ptr), ctypes.addressof(arg_n))
        block = 256
        grid = (n + block - 1) // block
        check(cuda.cuLaunchKernel(fn, grid, 1, 1, block, 1, 1, 0, None, params, None), "cuLaunchKernel")
        check(cuda.cuCtxSynchronize(), "cuCtxSynchronize")
        check(cuda.cuMemcpyDtoH_v2(host, dptr, nbytes), "cuMemcpyDtoH")
        wrong = sum(1 for i in range(0, n, 997) if host[i] != 2.0)
        check(cuda.cuMemFree_v2(dptr), "cuMemFree")
        if wrong == 0:
            print("RESULT ptx: OK (hand-written PTX loaded, ran and gave the right answer)")
            results["ptx"] = "OK"
        else:
            print(f"RESULT ptx: WRONG ANSWER in {wrong} sampled places")
            results["ptx"] = "wrong answer"
    except Exception as e:  # noqa: BLE001
        print("RESULT ptx: FAILED:", e)
        results["ptx"] = f"failed: {e}"

section("3. The internet from inside the notebook")
print("pip reachable:", run("pip download --no-deps -d /tmp/pipcheck tqdm 2>&1 | tail -1")[:120])
print("a web address:", run("python3 - <<'X'\nimport urllib.request\ntry:\n print(urllib.request.urlopen('https://huggingface.co', timeout=15).status)\nexcept Exception as e:\n print('failed:', e)\nX"))

section("Summary (copy this block back)")
print("where:", "Kaggle" if os.path.isdir("/kaggle") else "other", "| ptx:", results.get("ptx"))
print("finished (UTC):", time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime()))
print("Also tell us: the GPU hours left this week shown in the notebook's side panel, and how long the session ran.")
