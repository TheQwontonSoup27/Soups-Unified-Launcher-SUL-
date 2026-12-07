# 0023 — The owner's answers of 2026-12-07: the rig is the target, no licence for now with a contact notice, the go for Stage 2; and how GPU tests can run on their own

Date: 2026-12-07 (the owner's message: 04:09 Toronto time). Documents, a notice in the README and a test script; no change to the Rust workspace.

## 1. The owner's answers

| Point | Answer | Effect |
|---|---|---|
| The machine (decision 0022 section 2) | Confirmed: 64 GB RAM, RTX 3060 Ti, Ryzen 5 5600X, 500 GB NVMe M.2 drive. "I want the application to be built around those specifications." | The rig is the design target of the whole application and of Soup Models (section 2) |
| Can the AI testing be fully automated, or does it have to go through Kaggle by hand? | A question | Answered in section 3 |
| The licence (decision 0022 section 4) | "Right now, let's keep it as no license, so we keep everything but nobody else can use it or contribute. We'll decide on that when we get a full-on working application." | Option G stays (section 4) |
| A notice for visitors | Wants a notice saying to contact the owner before adding anything; does not want changes made without their say, nor to be blamed for things that do not work | README notice added (section 4) |
| The go for Stage 2 | "If that settles 2 to 4, go ahead and start stage 2." | Given, with Claude's reading in section 5 |

## 2. The machine

**Confirmed by the owner:** 64 GB of RAM, a GeForce RTX 3060 Ti (8 GB of video memory), a Ryzen 5 5600X (6 cores, 12 threads), a 500 GB NVMe M.2 drive. **Not repeated by the owner and so still taken from the Brief (section 7.1) and unconfirmed:** the 2 TB hard drive and the Windows version.

**What changes.** Decision 0020 (2026-12-05) proposed a floor machine of Windows 10, 4 GB of RAM, two old cores, no GPU and a hard drive, and the owner on 2026-12-05 asked for the AI to run on "the worst possible PC". On 2026-12-06 the owner said "focus on my machine and then work our way down" and now "built around those specifications". **Claude's call, for the owner to overrule:** the rig is the design target and the measuring stick for everything; the lower tiers of decision 0022 section 2 are kept as a **later fallback that is designed and measured after the rig works**, not as a constraint that shapes the first design. A feature that only works with more than the rig has is out of scope until the owner says otherwise.

## 3. Automating the tests: the options

**What cannot be automated from here.** This session runs in a cloud container with no GPU, and the owner's plan has no computer control, so Claude cannot start anything on the owner's PC. GitHub's free test servers (the CI that already checks every push) are, as far as Claude knows, machines without a GPU (not checked in this session). So a GPU test has to run on the owner's PC or on Kaggle or Colab; the question is only how much of it needs a person.

| Route | What the owner does | Fully automatic? | Good for | Cost and risk |
|---|---|---|---|---|
| A. The owner's PC, one command | Installs Python once, runs `python free-compute-smoke-test.py` (it writes `smoke-result.txt`), pastes the text back | The test is; carrying the result back is not | **The first measurements of the real target (bandwidth of the 3060 Ti, free video memory, with and without a game)** | Python must be installed; a person pastes |
| B. A "self-hosted runner" on the owner's PC | One-time setup of a GitHub program on the PC; after that, jobs in the repository run on the PC with its GPU and Claude reads their logs | **Yes** | Training and tests on the real card, results readable here without copying | **GitHub's own documentation recommends against it for public repositories** ("We recommend that you do not use self-hosted runners with public repositories", read on a quoted forum page): a forked copy can run code on the owner's PC through a pull request. It is only reasonable if the repository is private or the workflow is limited to the owner's manual trigger and fork pull requests are blocked. Not set up; the owner decides |
| C. Kaggle, started from GitHub | Creates a Kaggle account with a verified phone, makes an API token, stores it as a GitHub secret; a workflow then pushes a notebook and fetches its output | **Yes** after setup (the `kaggle kernels push`, `status` and `output` commands exist; one 2026 guide runs it from GitHub Actions with a secret named `KAGGLE_API_TOKEN`) | Overflow training on a free T4 when the PC is busy | Setup is the owner's; a T4 is a different card (16 GB, no bf16), so its speeds do **not** predict the rig; whether our own GPU code runs there is exactly what the smoke test measures; the 30-hours-a-week limit is second-hand (decision 0022 section 3) |
| D. Kaggle by hand | Pastes the script into a notebook | No | A one-off check | What was offered in decision 0022 |
| E. Tests that need no GPU | Nothing | **Yes, on every push** | Correctness of the model code on a tiny model, the tokenizer, the file formats, the evaluation scripts | Says nothing about speed or the quality of a trained model |

**Claude's recommendation (a call, open to overrule):** run **A now** (one run, optionally two: idle and beside a game), use **E** for everything that is correctness, and decide **B** only after the repository's visibility is settled; add **C** only when a training run is too big for the PC. "Testing the AI" splits in two: the code of the model and its tools can be tested automatically on every push (E); the speed and the quality of a trained model need the GPU (A, B or C).

**Sources:** the Kaggle command-line page (a stored copy of 2026-11-25) says push "uploads your local kernel file and its metadata to Kaggle" and runs it unless `--no-run` is given, and lists `kaggle kernels status` and `kaggle kernels output`; it does not describe authentication. One 2026 guide (stored copy 2026-12-02) describes a GitHub Actions workflow that pushes a notebook with one secret, `KAGGLE_API_TOKEN`, and does not describe polling. Both were read through a summarising fetch.

## 4. The licence and the visitor notice

- **No licence for now** (option G of decision 0022 section 4). The repository stays public. With no licence, as Claude understands it (not legal advice), others may view and fork it on GitHub but may not copy, change or use it beyond that. A licence is to be chosen when there is a complete working application; the decision is recorded as D-172.
- **The notice** is at the top of `README.md`: the repository has no licence and all rights are reserved; do not copy, reuse, or open pull requests without the owner's agreement; contact the owner first through the owner's GitHub account; the project is unfinished, unsupported, and the owner takes no responsibility for what others make from it. It uses only the GitHub account name: **no email or other contact was given, so none was invented.** A notice states the owner's wishes; it does not technically stop anyone from opening a pull request or an issue.
- **What would technically limit outside changes, not done (the owner's repository settings; Claude has not changed any setting):** GitHub's repository settings let an owner restrict who can comment or open pull requests (interaction limits) or make the repository private. The owner chooses; making it private also hides the work from everyone but invited people, which fits "nobody else can use it" best and is also the safe precondition for route B above.
- **The "blame" worry:** the notice says the project is unfinished and unsupported. Whether that protects the owner in law is for a lawyer.

## 5. The go for Stage 2: Claude's reading

The owner's condition was "if that settles 2 to 4". Point 2 (the machine) and point 4 (the licence) are settled. Point 3 (Kaggle) is not settled by a measurement, because the smoke test has not been run; but with the rig as the design target, **Kaggle matters only for overflow training**, so it does not decide the first design. Claude therefore treats the go as given, and carries the Kaggle question into Ch. 19 as a **measure-first** item with the smoke test as its gate. If the owner meant to wait for the printout, they can say so and Ch. 19 is held after the research stage.

## 6. Open points

1. The 2 TB hard drive and the Windows version (the Brief's rig; one line from the owner confirms).
2. Whether the lower tiers are a later fallback (section 2, Claude's call).
3. Which test route: A first is recommended; B depends on whether the repository becomes private.
4. Whether to restrict outside pull requests technically (section 4).
