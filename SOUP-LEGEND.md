# SOUP-LEGEND.md — how to read Soup Code

**Status: a design sketch (2026-12-06).** No Soup compiler exists yet, so nothing here has been run; the syntax is a first sketch that is only fixed by porting real code (`SUL-ARCHITECTURE.md` Ch. 18 §18.11 and §18.12). This legend lists what each word and part is for, in plain words, so that someone who has never seen the language can read a file. It is kept in step with Ch. 18; a planned gate (`soup gate legend`) will fail the build when a word in the grammar is missing here or a word here is not in the grammar. Every entry carries a status: **sketch** (the shape is proposed), **decided** (the owner decided it) or **open**.

## 1. Soup in one minute

- **Soup** is the language SUL and its AI are written in. Files end in `.soup`. In prose it is abbreviated **S**. The tool you run is `soup`; the compiler inside it is `soupc`. (decided)
- **One family, a few dialects.** There is one shared core (what a number is, who owns a piece of memory, what a program is allowed to touch) and a few *dialects* tailored to a job: **Systems** (general code), **Tensor** (AI maths), and possibly **Media**, **Data** and **Script**. A dialect exists only if it measurably beats writing the same thing in Systems. (decided)
- **Safe by default.** The compiler checks who owns each piece of data, so a whole class of crashes and security holes cannot be written. Touching raw memory, the clock, a file or the network needs a *capability* that the package's manifest grants. (sketch)
- **Small on purpose.** Functions can declare a *budget* (how much stack and heap they may use) that the build checks or measures. (sketch)

## 2. Reading one file, line by line (the sketch from Ch. 18 §18.12)

```soup
module sul.ring                       // 1
layout Header {                       // 2
    magic:    u32                     // 3
    version:  u16
    capacity: u32
    slot:     u32
}
choice RingError {                    // 4
    Full
    Empty
    Oversized { len: usize, max: usize }
}
fn push(edit ring: Ring, read payload: Slice<u8>) -> Result<Unit, RingError>   // 5
    budget stack <= 256 bytes, heap = 0                                        // 6
{
    require ring.header.capacity.is_power_of_two()                             // 7
    let max = ring.payload_max()                                               // 8
    if payload.len() > max {
        return fail(Oversized { len: payload.len(), max })                     // 9
    }
    ring.write(payload)
    return ok                                                                  // 10
}
```

1. `module` names this file: everything below belongs to `sul.ring`. Text after `//` is a comment for people.
2. `layout` declares a record whose bytes are **exactly** the fields in this order, with no hidden padding promised away. Used where the bytes matter (the ring in shared memory, files, the golden byte files).
3. A field is `name: type`. `u32` is a whole number from 0 to about four billion; `u16` is smaller; `usize` is as big as a memory address.
4. `choice` declares "exactly one of these": the ring is either full, or empty, or the payload is oversized (and then it says how big and how big allowed).
5. `fn` declares a function. `edit ring` means "I will change the ring, and nobody else may touch it while I do"; `read payload` means "I will only look at the payload". The function returns a `Result`: either `ok` or one of the `RingError`s. There is no null and no exception: failure is part of the result and must be handled.
6. `budget` is a promise the build checks: at most 256 bytes of stack and no heap at all, including everything this function calls.
7. `require` is a condition the caller must meet; it is checked in every test build.
8. `let` names a value that does not change afterwards (`var` would allow change).
9. `return fail(...)` leaves the function with an error.
10. `return ok` leaves it with success.

The second example in Ch. 18 (`dialect tensor`, `kernel`, `schedule`) shows the AI dialect: the `kernel` says **what** is computed, the `schedule` says **how** it runs (tiles, vector lanes), kept apart so the same maths can be re-tuned without being rewritten.

## 3. The words (35 reserved words; the limit is 40; status: sketch)

| Word | What it means in plain words | Example |
|---|---|---|
| `module` | Names this file's module | `module sul.ring` |
| `use` | Brings in names from another module | `use sul.trust.verify` |
| `needs` | Says this module uses a capability (section 6) | `needs clock` |
| `type` | A named shape of data; the compiler may reorder fields to save space | `type Ring { ... }` |
| `layout` | A shape whose bytes are exact and in order | `layout Header { ... }` |
| `choice` | Exactly one of several named possibilities | `choice RingError { ... }` |
| `fn` | A function | `fn push(...)` |
| `let` | A name for a value that cannot change | `let max = 4` |
| `var` | A name for a value that can change | `var count = 0` |
| `if`, `else` | Choose by a condition | `if x > 3 { ... }` |
| `match` | Choose by which `choice` a value is | `match error { Full => ... }` |
| `loop` | Repeat until a `break` | `loop { ... }` |
| `while` | Repeat while a condition holds | `while n > 0 { ... }` |
| `for`, `in` | Repeat for each item | `for x in items { ... }` |
| `break`, `continue` | Leave the loop; skip to the next round | |
| `return` | Leave the function with a value | `return ok` |
| `read` | Parameter: look, do not change | `read payload: Slice<u8>` |
| `edit` | Parameter: change it; nobody else may look meanwhile | `edit ring: Ring` |
| `take` | Parameter: the function becomes the owner (the caller no longer has it) | `take file: File` |
| `require`, `ensure`, `invariant` | Promises: before, after, always; checked in every test build | `require n > 0` |
| `budget` | How much stack and heap a function may use | `budget stack <= 4 KiB, heap = 0` |
| `allocates` | This function may allocate memory (so budgeted code cannot call it) | `fn load() allocates` |
| `recursive` | This function can call itself (so the bounded subset cannot use it) | `recursive fn walk(...)` |
| `raw` | A block that touches raw memory; needs the `raw_memory` capability | `raw { ... }` |
| `foreign` | Declares a function written in another language; needs `foreign(lib)` | `foreign fn compress(...)` |
| `pub` | Visible outside this module | `pub fn push(...)` |
| `test` | A test function, run by `soup test` | `test fn ring_roundtrip() { ... }` |
| `dialect` | First line of a module that is not plain Systems | `dialect tensor` |
| `kernel` | A tensor computation (Tensor dialect): what is computed | `kernel rms_norm(...)` |
| `schedule` | How a kernel runs (Tensor and Media dialects) | `schedule rms_norm { ... }` |

**Words that mean something in one place only** (not reserved elsewhere; sketch): `always` (after a contract: keep the check in release builds), `stack` and `heap` (inside `budget`), `tile`, `by` and `vectorize` (inside `schedule`).

**Library words** (not keywords; defined in the core library): `Maybe<T>` (a value or nothing), `Result<T, E>` (success or an error), `ok`, `fail(...)`, `Unit` (no value), `Slice<T>` (a borrowed run of values), `Buffer<T>` (an owned run), `Tensor<T, [shape]>` (an array with named sizes), whole numbers `u8`, `u16`, `u32`, `u64`, `usize`, `i8` … `i64`, and floats `f16`, `f32`, `f64`.

## 4. The three parameter words (the part that replaces what Rust writes as `&`, `&mut` and move)

Think of a library book. `read`: you may read the book while it stays on the shelf; many people may do this at once. `edit`: you borrow it to write in the margins; nobody else may read or write in it until you return it. `take`: you are given the book; it is now yours and the library no longer has it. The compiler checks this everywhere, so two parts of a program can never write to the same data at the same time and nothing is used after it is gone. (sketch)

## 5. Numbers and overflow

`+`, `-` and `*` stop the program with an error if the result does not fit; if wrap-around is wanted (hashes, codecs) the code says so with a named function such as `wrapping_add` or `saturating_add`. (sketch; Ch. 18 §18.4 rule 3)

## 6. Capabilities: what a package is allowed to touch

A package lists what it may use in its manifest, `soup.toml` (an ordinary TOML file); a module says `needs` for each one it uses; the capability is passed down as a value that cannot be copied or forged. (sketch)

| Capability | Plain meaning |
|---|---|
| `clock` | read the time |
| `file(path)` | read or write files under that path |
| `net(surface)` | use one named network connection that the plan declares |
| `process` | start or stop other programs |
| `raw_memory` | use raw pointers and shared memory |
| `foreign(lib)` | call code written in another language |
| `gpu`, `audio`, `capture` | use those devices (later layers) |

`soup gate capabilities` prints every package that holds `raw_memory` or `foreign`; the list must match the approved one. There is **no kernel capability**: Soup cannot build kernel-mode code. (decided: no kernel code; sketch: the rest)

## 7. The dialects

| Dialect | For | Status |
|---|---|---|
| Systems | everything that is not a dialect: rings, vault, watchdog, launcher, the compiler | committed |
| Tensor | AI kernels and model graphs; the algorithm kept apart from its schedule; memory planned at build time | committed |
| Media | video and audio transforms and codecs | candidate (must beat Systems on a measured test) |
| Data | file and wire layouts; generates readers and writers | candidate (starts as `layout` plus a generator in Systems) |
| Script | small sandboxed programs for mods and for tool calls the AI writes | candidate, probably a separate interpreter (the owner is told when decided) |

## 8. The tool `soup` (planned)

| Command | What it does |
|---|---|
| `soup build` | compile a package |
| `soup test` | run the `test` functions |
| `soup fmt` | the one code style (there is only one) |
| `soup lint` | the rules that replace the Rust-era AST guards |
| `soup gate <name>` | run a named check: `spec` (compare with the Rust stage 0), `capabilities`, `budgets`, `legend`, `reproducible` |

## 9. Where things are

| What | Where |
|---|---|
| The design of the language | `SUL-ARCHITECTURE.md`, Ch. 18 (use the Chapter Index) |
| Why each choice was made, and the evidence | `docs/decisions/0020-…`, `0021-…`, and `docs/investigations/soup-prior-art-2026-12-06.md` |
| The Rust workspace (stage 0, frozen) | `crates/` and `xtask/` |
| Every link that was read | `docs/references.md` |

## 10. Plain glossary

- **Stage 0**: the Rust code that exists today. It is the bootstrap and the specification Soup is checked against.
- **SIR**: the form every Soup program is turned into before machine code; carries ownership, layouts, capabilities and budgets so a step cannot lose them. (working name)
- **Verifier**: the checker that runs on SIR after every step.
- **Dialect**: a version of the language tailored to one job, sharing the core.
- **Layout**: the exact bytes of a record.
- **Capability**: permission to touch something outside plain computation.
- **Budget**: a promise about stack and heap use, checked or measured.
- **Gate**: a named check that must pass.
- **Self-hosting**: the compiler written in Soup compiling itself.
- **Bake-off**: a measured comparison of candidate backends on real SUL code.
- **Adopt, mimic, ignore**: use existing code through a compatibility layer; write own code that does the same job having learned from it; leave it alone.
