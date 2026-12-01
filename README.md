# Phantom

Phantom is a fully encrypted RISC-V virtual machine that executes encrypted RISC-V binaries on encrypted inputs.

It enables black-box execution of any RISC-V program, allowing developers to write code with hidden instructions, constants, states, and make its encrypted version public. The encrypted version can then be executed on any arbitrary encrypted inputs using the Phantom VM.

<p align="center">
  <img src="doc/phantom.png" alt="Phantom Overview"/>
</p>

## Building Phantom

We provide a setup script at [setup.sh](./scripts/setup.sh) to build Phantom and required dependencies from scratch on a fresh Debian/Ubuntu machine.

## How to use Phantom

Developers write their programs in Rust, which are then compiled into RISC-V binaries. These binaries are transformed into a polynomial representation, optimized for execution within the plaintext space of RLWE-based FHE.
These polynomials are then encrypted, producing the encrypted program, which can then be executed by the Phantom VM on arbitrary encrypted and/or plaintext inputs.

To use, we recommend to look at full end to end examples in `compiler-tests` directory. In particular, the [template](./compiler-tests/template/) example to start programming in Phantom, and [otc](./compiler-tests/otc/) for a more advanced example.

## Architecture

Phantom VM is a collection of FHE circuits that collectively simulate a RISC-V virtual machine.
The Phantom VM is implemented in the [fhevm](./fhevm) directory.
The architecture of the Phantom VM is described in [doc/spec.png](./doc/spec.png).
It consists of 6 major components:
- Reading the instruction components from the ROM
- Reading the registers
- Reading the RAM
- Updating the registers
- Updating the RAM
- Updating the PC

The dependency graph of the operations performed in these components is described in [doc/costs.md](./doc/costs.md), which shows how Phantom can be further parallelized.

## Benchmark

We benchmark Phantom on a AWS r6i.metal, with support for AVX2 and FMA instructions, parallelized across 32 cores, and measure the runtime of a single cycle and all 6 components.

Average Cycle Time: 655.711279ms
  1. Read and prepare instruction components: 128.463434ms
     - Read instruction components: 28.019331ms
     - Prepare instruction components: 100.443453ms
  2. Read and prepare registers: 106.049704ms
     - Read registers: 7.524631ms
     - Prepare registers: 98.524193ms
  3. Read ram: 71.201851ms
  4. Update registers: 203.944757ms
     - Evaluate rd ops: 133.086641ms
     - Blind selection: 1.544176ms
     - Write rd: 69.312716ms
  5. Update ram: 72.566678ms
  6. Update pc: 73.433935ms
     - PC update BDD: 18.872475ms
     - PC prepare: 54.560689ms


To reproduce benchmarks for a single cycle, set the number of threads and run:
```
# Without AVX2 and FMA support
PHANTOM_THREADS=[# of threads] cargo bench --package fhevm --bench cycle

# With AVX2 and FMA support
RUSTFLAGS="-C target-feature=+avx2,+fma" PHANTOM_THREADS=[# of threads] cargo bench --package fhevm --bench cycle

# With AVX-512F support (implies AVX2 and FMA, so the AVX2 backends stay available)
RUSTFLAGS="-C target-feature=+avx512f" PHANTOM_BACKEND=fft64-avx512 PHANTOM_THREADS=[# of threads] cargo bench --package fhevm --bench cycle
```

`PHANTOM_THREADS` sets the number of worker threads and `PHANTOM_BACKEND` selects the
[poulpy](https://github.com/poulpy-fhe/poulpy) backend:

| `PHANTOM_BACKEND` | backend | threading |
|---|---|---|
| `fft64-avx` (default with AVX2/FMA) | `FFT64Avx` | Phantom's own loops on `std` threads; poulpy's operations serial |
| `fft64-avx-rayon` | `FFT64AvxRayon` | every loop, Phantom's and poulpy's, on a rayon pool of `PHANTOM_THREADS` threads |
| `fft64-ref` (default otherwise) | `FFT64Portable` | as `fft64-avx`, portable |
| `fft64-avx512` | `FFT64Avx512` | as `fft64-avx`; needs a build with `+avx512f` |
| `fft64-avx512-rayon` | `FFT64Avx512Rayon` | as `fft64-avx-rayon`; needs a build with `+avx512f` |

The AVX-512 backends are compiled in only when `RUSTFLAGS` enables `avx512f` (for example
`-C target-feature=+avx512f` or `-C target-cpu=native` on an AVX-512 CPU), so other builds
are unaffected. They are opt-in: on an AMD Ryzen Threadripper PRO 7965WX (Zen 4, which
executes AVX-512 as two 256-bit halves) a cycle took 1.01 s on `fft64-avx512` and 1.03 s on
`fft64-avx` at 16 threads, a difference within noise. CPUs with full-width AVX-512 units
may differ.

At Phantom's ring size (N = 1024) the rayon backend is much slower than `fft64-avx` with
Phantom's own threads (measured on the template program with poulpy 0.8.3: 12 s versus
1.55 s per cycle at 16 threads), because poulpy's kernels split into fine-grained rayon
tasks; it is kept selectable for comparison with future poulpy releases.

## Acknowledgement

Development of Phantom is primarily supported by the [Ethereum foundation](https://ethereum.foundation/).
