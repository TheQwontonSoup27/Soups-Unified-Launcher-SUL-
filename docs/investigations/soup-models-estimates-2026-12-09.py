"""Back-of-envelope numbers behind Ch. 19 (Soup Models), decision 0025.

Everything printed here is ARITHMETIC on stated assumptions. Nothing was measured on the owner's RTX 3060 Ti.
Run: python soup-models-estimates-2026-12-09.py    (plain Python 3, no packages)
Assumptions (change them and rerun): effective training throughput 6, 10 or 13 TFLOPS (about 20% to 40% of the card's
estimated 32 TFLOPS dense 16-bit tensor peak with 32-bit accumulation); training cost 6 x parameters x tokens (it ignores
attention and the extra pass of gradient checkpointing, so real runs cost more); inference weights at 4.89 bits (Q4_K_M).
"""
# Back-of-envelope numbers for Ch. 19 (all arithmetic; nothing measured).
def params(d, L, V, kv_frac=0.25, mlp_mult=4):
    attn = d*d + 2*d*(d*kv_frac) + d*d          # Wq, Wk, Wv (GQA), Wo
    mlp = 2*d*(mlp_mult*d)                      # non-gated: up and down
    return L*(attn+mlp), V*d                    # layers, embedding (tied)
cfgs = {"XS": (512,12,16384,8), "S": (768,16,24576,8), "M": (1024,20,32768,8), "L": (1280,24,32768,10)}
print("config  d   L  V   layers(M) embed(M) total(M)")
rows={}
for k,(d,L,V,h) in cfgs.items():
    a,e = params(d,L,V); rows[k]=(a,e,a+e)
    print(f"{k:3} {d:5} {L:3} {V:6} {a/1e6:8.1f} {e/1e6:8.1f} {(a+e)/1e6:8.1f}")
print()
print("Training time in days = 6*N*D / (effective TFLOPS * 86400); N counts layers plus tied output matrix")
for k,(a,e,t) in rows.items():
    N=a+e
    for dm in (20, 50, 100):
        D=min(dm*N, 20e9)
        fl=6*N*D
        s=" ".join(f"{fl/(tf*1e12*86400):6.1f}d@{tf}" for tf in (6,10,13))
        print(f"{k:3} N={N/1e6:6.0f}M D={D/1e9:5.1f}B ({D/N:5.0f} tok/param) FLOPs={fl:.2e}  {s}")
print()
print("Training memory (GB) for weights+grads+optimiser, before activations")
for k,(a,e,t) in rows.items():
    N=a+e
    print(f"{k:3} fp32 master+fp32 grad+Adam(2x fp32)=16B/param: {N*16/1e9:5.2f} GB; Muon-style 12B: {N*12/1e9:5.2f}; bf16 weights+bf16 grads+8-bit Adam (about 6B): {N*6/1e9:5.2f}")
print()
print("Inference: weight file sizes (GB) and KV bytes per token (fp16 keys and values)")
for k,(d,L,V,h) in cfgs.items():
    N=sum(rows[k][:2]); hd=d//h; kvh=max(1,h//4)
    kv_all=2*L*kvh*hd*2
    glob=max(1,L//4); kv_mix=2*(glob*kvh*hd*2)  # local layers bounded by a 512-token window
    print(f"{k:3} Q4 (4.89 bpw) {N*4.89/8/1e9:5.2f}  Q8 {N*8.5/8/1e9:5.2f}  ternary (~2 bpw) {N*2/8/1e9:5.2f}  KV/token all-global {kv_all} B, 3:1 mix long part {kv_mix} B; 4096-token context all-global {kv_all*4096/1e6:6.1f} MB, 3:1 mix {(kv_mix*4096+ 2*(L-glob)*kvh*hd*2*512)/1e6:6.1f} MB")
print()
print("Data on disk: tokens x 2 bytes (16-bit ids)")
for D in (1e9,5e9,10e9,20e9): print(f"{D/1e9:4.0f}B tokens = {D*2/1e9:5.1f} GB")
print()
print("Decode ceiling = memory bandwidth / bytes read per token (448 GB/s for the 14 Gbps GDDR6 card; 608 GB/s if the GDDR6X variant)")
for name,gb in (("Combat-size 2B model Q4 (~1.4 GB)",1.4),("7B Q4_K_M (~4.4 GB)",4.4),("own M-size Q4",rows['M'][2]*4.89/8/1e9),("own S-size Q4",rows['S'][2]*4.89/8/1e9)):
    print(f"{name:36} {448/gb:7.0f} tok/s ceiling at 448 GB/s; {608/gb:7.0f} at 608")
print()
print("A 7B teacher batched 16 streams at a guessed 300 tok/s total makes", f"{300*86400/1e6:.0f}M tokens/day; 100M tokens takes {100e6/(300*86400):.1f} days (guess; to be measured)")
