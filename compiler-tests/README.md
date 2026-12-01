# End-to-end Examples of Phantom

This directory contains end-to-end examples of using Phantom.

* Template: Simple example to get started with Phantom. Evaluates an encrypted polynomial on the encrypted input.
* Uniswap: Constant function automated market maker (CF-AMM) program that executes encrypted trade on encrypted pool.
* Sub-word: Byte and halfword loads (`lb`, `lbu`, `lh`, `lhu`) at every offset of a word, and byte and halfword stores read back. Run it with `PHANTOM_DEBUG=true` to check every cycle.

# Building from scratch

You can run `scripts/setup.sh` from the repository root to build the project from scratch on a fresh Ubuntu/Debian machine.