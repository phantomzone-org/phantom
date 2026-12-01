# Phantom: artifact

Phantom is a fixed-time universal FHE-RAM machine: it executes RV32I binaries,
compiled with the standard Rust toolchain, with the program counter, registers,
RAM and ROM encrypted under GLWE-based FHE. This repository contains the code
needed to reproduce the evaluation of the paper: the per-cycle timings and the
noise measurements on the automated market maker (AMM) program.

The FHE layer is the open-source Rust library
[poulpy](https://crates.io/crates/poulpy-core), fetched from crates.io by Cargo.

## Contents

| Path | Content |
|---|---|
| `fhevm/` | The encrypted VM: memory (blind retrieval, stateful read, blind write), circuit bootstrapping, BDD circuits for the RV32I operations, and the cycle. Parameters are in `fhevm/src/parameters.rs`. |
| `compiler/` | Loads a RISC-V ELF, encrypts ROM, RAM and inputs, and drives the encrypted VM. It also runs a plaintext reference VM, to which the encrypted output is compared. |
| `runtime/`, `macros/` | Runtime support for the guest programs. |
| `compiler-tests/uniswap/` | Constant-function AMM: one trade on an encrypted pool and account. Used for the cycle-time table and the noise-evolution figure. |
| `compiler-tests/template/` | Polynomial evaluation on an encrypted input. Used as a second program in the noise analysis. |
| `compiler-tests/subword/` | Byte and halfword loads (`lb`, `lbu`, `lh`, `lhu`) at every offset of a word, and byte and halfword stores read back. |
| `scripts/setup.sh` | Installs the dependencies on a fresh Debian/Ubuntu machine. |

## Requirements

- x86-64 Linux with AVX2 and FMA (any recent CPU). AVX-512 is optional.
- Rust nightly and the `riscv32i-unknown-none-elf` target, which compiles the
  guest programs: `rustup default nightly && rustup target add riscv32i-unknown-none-elf`.
- A C toolchain, `pkg-config` and `libfontconfig1-dev` (the tests plot noise).

`scripts/setup.sh` installs all of the above. Run it from the repository root;
it ends by building the workspace.

## Reproducing the results

All commands set `RUSTFLAGS="-C target-feature=+avx2,+fma"`: the default
backend needs AVX2 and FMA at compile time.

### Cycle time (Table 2)

```sh
cd compiler-tests/uniswap
RUSTFLAGS="-C target-feature=+avx2,+fma" PHANTOM_THREADS=32 \
  PHANTOM_VERBOSE_TIMINGS=true PHANTOM_DEBUG=false MAX_CYCLES=300 cargo run --release
```

The program needs 235 cycles and runs for `MAX_CYCLES=300`, idling after it
terminates; every cycle performs the same operations. Each cycle prints its
time and the breakdown into the seven steps of the table (prepare PC, read and
prepare ROM, read and prepare registers, read RAM, update registers, update RAM,
update PC), with their substeps. The program then decrypts the output, checks
that it equals the output of the plaintext reference VM, and checks the
resulting pool and account against a plaintext computation of the trade.

The paper's timings were measured on an AWS r6i.metal instance (Intel Xeon,
Ice Lake) with 32 threads. `PHANTOM_THREADS` defaults to the number of physical
cores.

### Noise (Figure 2)

```sh
cd compiler-tests/uniswap
RUSTFLAGS="-C target-feature=+avx2,+fma" PHANTOM_THREADS=32 \
  PHANTOM_VERBOSE_TIMINGS=false PHANTOM_DEBUG=true MAX_CYCLES=1024 cargo run --release
```

With `PHANTOM_DEBUG=true` the VM decrypts its state at every step of every cycle
and prints, for each value read or written (PC, decoded instruction fields,
register operands, RAM address and word, written register and RAM values, PC
update), the decrypted value, the expected value from the plaintext reference
VM, and the noise. It also prints the minimum and maximum noise over the
register file and over the RAM. Noise is the log2 of the largest coefficient
error, as a fraction of the torus; a bit is encoded at 2^-2, so decryption is
correct while it stays below -3.

The paper also uses the template program (`compiler-tests/template`) with
`MAX_CYCLES=700`.

### Sub-word memory accesses

```sh
cd compiler-tests/subword
RUSTFLAGS="-C target-feature=+avx2,+fma" PHANTOM_THREADS=32 \
  PHANTOM_DEBUG=true cargo run --release
```

The program loads bytes and halfwords, signed and unsigned, at every offset of
a word, including at an offset read from the input, and reads back bytes and
halfwords it stores. It runs for 260 cycles (it needs 236). With
`PHANTOM_DEBUG=true` the decrypted state of every cycle is checked against a
plaintext model of the VM. The program then checks that its output equals the
output of the plaintext reference VM, and that the 28 loaded values match the
RISC-V semantics computed from the input bytes.

### Single-cycle benchmark and tests

```sh
# One cycle of a fixed program, with Criterion
RUSTFLAGS="-C target-feature=+avx2,+fma" PHANTOM_THREADS=32 cargo bench --package fhevm --bench cycle

# Correctness tests of the VM components and of complete cycles
RUSTFLAGS="-C target-feature=+avx2,+fma" cargo test --release --package fhevm
```

## Configuration

| Variable | Meaning |
|---|---|
| `PHANTOM_THREADS` | Number of worker threads (default: physical cores). |
| `PHANTOM_BACKEND` | FHE backend, see below. |
| `PHANTOM_VERBOSE_TIMINGS` | Print the per-step timing of every cycle. |
| `PHANTOM_DEBUG` | Decrypt and check every step, and print its noise. |
| `MAX_CYCLES` | Number of cycles `T` to execute. |

| `PHANTOM_BACKEND` | Backend | Threading |
|---|---|---|
| `fft64-avx` (default with AVX2/FMA) | `FFT64Avx` | Phantom's loops on `std` threads; poulpy's operations serial |
| `fft64-avx-rayon` | `FFT64AvxRayon` | every loop on a rayon pool of `PHANTOM_THREADS` threads |
| `fft64-ref` | `FFT64Portable` | as `fft64-avx`, portable |
| `fft64-avx512` | `FFT64Avx512` | as `fft64-avx`; needs a build with `+avx512f` |
| `fft64-avx512-rayon` | `FFT64Avx512Rayon` | as `fft64-avx-rayon`; needs a build with `+avx512f` |

The AVX-512 backends are compiled in only when `RUSTFLAGS` enables `avx512f`
(for example `-C target-feature=+avx512f`, which implies AVX2 and FMA).

## Parameters

`fhevm/src/parameters.rs` sets the parameters of the paper: GLWE ring degree
N = 1024 and rank 2, LWE dimension n = 679, limbs of 15 bits, 30-bit GLWE
ciphertexts, 45-bit GGSW ciphertexts and 60-bit circuit bootstrapping. The GLWE
secret is ternary, the LWE secret binary in 97 blocks of 7, and errors are
discrete Gaussian with sigma = 3.2.

## Library version

The timings reported in the paper were measured with poulpy 0.7.0, which has
since been yanked from crates.io. This snapshot is updated to the latest
release, poulpy 0.10.0.