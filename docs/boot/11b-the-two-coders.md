# Card 11b: the two local coders (third-party pages, untested; confirm before relying)

The owner will use Flint 1.1 and Inkling 2 Mini, both with refusals removed ("abliterated"), harnessed, as the coders. He wrote the second name as "inlinking 2 mini"; I read it as Inkling 2 Mini. The facts come from public listing pages read on 2026-12-13, not from tests on the rig.

**Flint 1.1.** Mixture of experts: 39.8 billion parameters in all, about 2.5 billion used per token ("40B-A2.5B"). Native context up to 262,144 tokens. An Ollama listing gives UD-Q4_K_XL at 23.4 GB and Q8_0 at 39.4 GB (the same page also shows 25 GB and 42 GB, so the sizes disagree). Per the page it improves agentic coding, tool calling and 4-bit robustness over Flint 1.0, and reports 76.6% on SWE-bench Verified and 64.5% on Terminal-Bench 2.1 (the maker's numbers). The listing does not state the licence or whether it is abliterated. The abliterated 1.0 builds in card 11 may not exist for 1.1: confirm the exact file and its SHA-256.

**Inkling 2 Mini.** A Thinking Machines model released 2026-11-20 under Apache 2.0, per the publisher of one uncensored build. Mixture of experts: 26.4 billion in all, 3.4 billion active per token (128 experts, 8 active). Context claimed: 1,048,576 tokens. Text and image input. Vendor figure: 79.2 on SWE-bench Verified. That publisher's GGUF sizes: IQ2_M 8.67 GB, IQ3_S 13.34 GB, Q4_K 16.53 GB, Q8_0 27.74 GB; it suggests about 12,000 tokens of context on a 12 GB card at IQ2_M. At least eight uncensored builds exist (abliteration, Heretic and others), measured on different prompts, so their numbers cannot be compared. Pin one build by file name and SHA-256.

**On the rig (8 GB video memory, 64 GB RAM).** Both are mixtures of experts, so most weights can sit in system RAM and only the few active experts work per token. Speed is unmeasured. Measure tokens per second, the largest context that fits, and the pass rate on a fixed set of SUL tasks judged by SUL's own checks (card 11, "Measure first"). The conversation share is about 15,000 tokens whatever context a model claims.

**Caution.** With refusals removed, the harness is the only barrier (card 07). Text a model reads can steer it: treat outside text as data.

Full text: card 11 (Flint 1.0 research); `docs/decisions/0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md` section 6.
Next card: 12.
