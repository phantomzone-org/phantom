use std::collections::HashMap;

use poulpy_bin_fhe::{
    bdd_arithmetic::{
        FheUint, FheUintAdd, FheUintAnd, FheUintOr, FheUintPrepared, FheUintSll, FheUintSlt,
        FheUintSltu, FheUintSra, FheUintSrl, FheUintSub, FheUintXor, UnsignedInteger,
    },
    BDDCircuitExecute2WTo1W,
};
use poulpy_core::layouts::{GGSWInfos, GLWEInfos, GetAutomorphismKey};
use poulpy_hal::{
    layouts::{Module, ScratchArena},
    AlignedBuf,
};

#[allow(unused_imports)]
use crate::backend::prelude::*;
use crate::{
    backend::{for_each_with_scratch, worker_bytes, PhantomBackend, PhantomModule},
    RD_UPDATE,
};

/// Defines a two-word to one-word operation on `FheUint<AlignedBuf, u32, i64>`
/// backed by a generated BDD circuit, with the same method shape as poulpy's
/// own `FheUint*` arithmetic traits.
macro_rules! define_rd_update_op {
    ($trait_name:ident, $method_name:ident, $output_circuits:path) => {
        paste::paste! {
            pub trait $trait_name<BE: PhantomBackend> {
                #[allow(clippy::too_many_arguments)]
                fn [<$method_name _multi_thread>]<H>(
                    &mut self,
                    module: &Module<BE>,
                    threads: usize,
                    a: &FheUintPrepared<AlignedBuf, u32, BE>,
                    b: &FheUintPrepared<AlignedBuf, u32, BE>,
                    key: &H,
                    scratch: &mut ScratchArena<'_, BE>,
                ) where
                    H: GetAutomorphismKey<BE>,
                    Module<BE>: BDDCircuitExecute2WTo1W<BE>;

                fn [<$method_name _tmp_bytes>]<R, G, H>(
                    &self,
                    module: &Module<BE>,
                    res_infos: &R,
                    ggsw_infos: &G,
                    key: &H,
                ) -> usize
                where
                    R: GLWEInfos,
                    G: GGSWInfos,
                    H: GetAutomorphismKey<BE>,
                    Module<BE>: BDDCircuitExecute2WTo1W<BE>;
            }

            impl<BE: PhantomBackend> $trait_name<BE> for FheUint<AlignedBuf, u32, i64> {
                fn [<$method_name _multi_thread>]<H>(
                    &mut self,
                    module: &Module<BE>,
                    threads: usize,
                    a: &FheUintPrepared<AlignedBuf, u32, BE>,
                    b: &FheUintPrepared<AlignedBuf, u32, BE>,
                    key: &H,
                    scratch: &mut ScratchArena<'_, BE>,
                ) where
                    H: GetAutomorphismKey<BE>,
                    Module<BE>: BDDCircuitExecute2WTo1W<BE>,
                {
                    module.bdd_circuit_execute_2w_to_1w_multi_thread(
                        threads,
                        self,
                        a,
                        b,
                        &$output_circuits,
                        key,
                        scratch,
                    )
                }

                fn [<$method_name _tmp_bytes>]<R, G, H>(
                    &self,
                    module: &Module<BE>,
                    res_infos: &R,
                    ggsw_infos: &G,
                    key: &H,
                ) -> usize
                where
                    R: GLWEInfos,
                    G: GGSWInfos,
                    H: GetAutomorphismKey<BE>,
                    Module<BE>: BDDCircuitExecute2WTo1W<BE>,
                {
                    module.bdd_circuit_execute_2w_to_1w_tmp_bytes::<_, u32, _, _, _>(
                        res_infos,
                        ggsw_infos,
                        &$output_circuits,
                        key,
                    )
                }
            }
        }
    };
}

define_rd_update_op!(Auipc, auipc, crate::codegen::codegen_auipc::OUTPUT_CIRCUITS);
define_rd_update_op!(Jalr, jalr, crate::codegen::codegen_jalr::OUTPUT_CIRCUITS);
define_rd_update_op!(Lui, lui, crate::codegen::codegen_lui::OUTPUT_CIRCUITS);

pub trait Evaluate<T: UnsignedInteger, BE: PhantomBackend> {
    /// Scratch bytes needed by [`Self::eval_enc`] with one thread.
    fn eval_enc_tmp_bytes<R, G, H>(
        &self,
        module: &Module<BE>,
        res_infos: &R,
        ggsw_infos: &G,
        keys: &H,
    ) -> usize
    where
        R: GLWEInfos,
        G: GGSWInfos,
        H: GetAutomorphismKey<BE>,
        Module<BE>: PhantomModule<BE>;

    #[allow(clippy::too_many_arguments)]
    fn eval_enc<H>(
        &self,
        threads: usize,
        module: &Module<BE>,
        res: &mut FheUint<AlignedBuf, u32, i64>,
        rs1: &FheUintPrepared<AlignedBuf, u32, BE>,
        rs2: &FheUintPrepared<AlignedBuf, u32, BE>,
        imm: &FheUintPrepared<AlignedBuf, u32, BE>,
        pc: &FheUintPrepared<AlignedBuf, u32, BE>,
        ram: &FheUint<AlignedBuf, u32, i64>,
        keys: &H,
        scratch: &mut ScratchArena<'_, BE>,
    ) where
        H: GetAutomorphismKey<BE>,
        Module<BE>: PhantomModule<BE>;
}

impl<BE: PhantomBackend> Evaluate<u32, BE> for RD_UPDATE {
    fn eval_enc_tmp_bytes<R, G, H>(
        &self,
        module: &Module<BE>,
        res_infos: &R,
        ggsw_infos: &G,
        keys: &H,
    ) -> usize
    where
        R: GLWEInfos,
        G: GGSWInfos,
        H: GetAutomorphismKey<BE>,
        Module<BE>: PhantomModule<BE>,
    {
        // A `FheUint` is only needed to name the op's `*_tmp_bytes` method.
        let probe: FheUint<AlignedBuf, u32, i64> =
            FheUint::alloc(module, res_infos.base2k(), res_infos.k(), res_infos.rank());
        // The load ops copy the loaded word, then zero and sign-extend bytes.
        let byte_ops: usize = module
            .glwe_copy_tmp_bytes(res_infos, res_infos)
            .max(FheUint::<AlignedBuf, u32, i64>::zero_byte_tmp_bytes(
                module, res_infos, keys,
            ))
            .max(FheUint::<AlignedBuf, u32, i64>::sext_tmp_bytes(
                module, res_infos, keys,
            ));
        match self {
            Self::NONE => 0,
            Self::AUIPC => probe.auipc_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::JAL | Self::JALR => probe.jalr_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::LUI => probe.lui_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::ADD | Self::ADDI => probe.add_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::SUB => probe.sub_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::SLL | Self::SLLI => probe.sll_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::SLT | Self::SLTI => probe.slt_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::SLTU | Self::SLTIU => probe.sltu_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::XOR | Self::XORI => probe.xor_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::SRL | Self::SRLI => probe.srl_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::SRA | Self::SRAI => probe.sra_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::OR | Self::ORI => probe.or_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::AND | Self::ANDI => probe.and_tmp_bytes(module, res_infos, ggsw_infos, keys),
            Self::LB | Self::LBU | Self::LH | Self::LHU | Self::LW => byte_ops,
            _ => 0,
        }
    }

    fn eval_enc<H>(
        &self,
        threads: usize,
        module: &Module<BE>,
        res: &mut FheUint<AlignedBuf, u32, i64>,
        rs1: &FheUintPrepared<AlignedBuf, u32, BE>,
        rs2: &FheUintPrepared<AlignedBuf, u32, BE>,
        imm: &FheUintPrepared<AlignedBuf, u32, BE>,
        pc: &FheUintPrepared<AlignedBuf, u32, BE>,
        ram: &FheUint<AlignedBuf, u32, i64>,
        keys: &H,
        scratch: &mut ScratchArena<'_, BE>,
    ) where
        H: GetAutomorphismKey<BE>,
        Module<BE>: PhantomModule<BE>,
    {
        match self {
            Self::NONE => {}
            Self::AUIPC => res.auipc_multi_thread(module, threads, pc, imm, keys, scratch),
            Self::JAL => res.jalr_multi_thread(module, threads, pc, pc, keys, scratch), // ok? second input is not used
            Self::JALR => res.jalr_multi_thread(module, threads, pc, pc, keys, scratch), // ok? second input is not used
            Self::LUI => res.lui_multi_thread(module, threads, imm, imm, keys, scratch),
            Self::ADD => res.add_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SUB => res.sub_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SLL => res.sll_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SLT => res.slt_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SLTU => res.sltu_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::XOR => res.xor_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SRL => res.srl_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SRA => res.sra_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::OR => res.or_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::ADDI => res.add_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::AND => res.and_multi_thread(module, threads, rs1, rs2, keys, scratch),
            Self::SLTIU => res.sltu_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::XORI => res.xor_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::ORI => res.or_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::ANDI => res.and_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::SLLI => res.sll_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::SRLI => res.srl_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::SRAI => res.sra_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::SLTI => res.slt_multi_thread(module, threads, rs1, imm, keys, scratch),
            Self::LB => {
                module.glwe_copy(res, ram, scratch);
                res.zero_byte(module, 1, keys, scratch);
                res.zero_byte(module, 2, keys, scratch);
                res.zero_byte(module, 3, keys, scratch);
                res.sext(module, 0, keys, scratch);
            }
            Self::LBU => {
                module.glwe_copy(res, ram, scratch);
                res.zero_byte(module, 1, keys, scratch);
                res.zero_byte(module, 2, keys, scratch);
                res.zero_byte(module, 3, keys, scratch);
            }
            Self::LH => {
                module.glwe_copy(res, ram, scratch);
                res.zero_byte(module, 2, keys, scratch);
                res.zero_byte(module, 3, keys, scratch);
                res.sext(module, 1, keys, scratch);
            }
            Self::LHU => {
                module.glwe_copy(res, ram, scratch);
                res.zero_byte(module, 2, keys, scratch);
                res.zero_byte(module, 3, keys, scratch);
            }
            Self::LW => {
                module.glwe_copy(res, ram, scratch);
            }
            _ => {
                unimplemented!()
            }
        }
    }
}

/// Evaluates every op of `ops` on the same operands, one op per task over at
/// most `threads` workers, writing `res[i] = ops[i](...)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_ops_parallel<H, BE: PhantomBackend>(
    threads: usize,
    module: &Module<BE>,
    ops: &[RD_UPDATE],
    res: &mut [FheUint<AlignedBuf, u32, i64>],
    rs1: &FheUintPrepared<AlignedBuf, u32, BE>,
    rs2: &FheUintPrepared<AlignedBuf, u32, BE>,
    imm: &FheUintPrepared<AlignedBuf, u32, BE>,
    pc: &FheUintPrepared<AlignedBuf, u32, BE>,
    ram: &FheUint<AlignedBuf, u32, i64>,
    keys: &H,
    scratch: &mut ScratchArena<'_, BE>,
) where
    H: Sync + GetAutomorphismKey<BE>,
    Module<BE>: PhantomModule<BE>,
{
    assert_eq!(ops.len(), res.len());
    if res.is_empty() {
        return;
    }
    let per_worker: usize = worker_bytes::<BE>(
        ops.iter()
            .map(|op| op.eval_enc_tmp_bytes(module, &res[0], rs1, keys))
            .max()
            .unwrap_or(0),
    );
    for_each_with_scratch(threads, res, 0, per_worker, scratch, &|i, out, scratch| {
        ops[i].eval_enc(
            1,
            module,
            out,
            rs1,
            rs2,
            imm,
            pc,
            ram,
            keys,
            &mut scratch.borrow(),
        );
    });
}

/// Number of bytes in a RAM word.
const WORD_BYTES: usize = 4;

/// Number of address bits selecting a byte within a RAM word.
const WORD_OFFSET_BITS: usize = 2;

/// Scratch bytes of [`align_loaded_word`] into `res_infos`, with the address
/// bits laid out as `addr_infos`: its blind selection.
pub(crate) fn align_loaded_word_tmp_bytes<R, A, BE: PhantomBackend>(
    module: &Module<BE>,
    res_infos: &R,
    addr_infos: &A,
) -> usize
where
    R: GLWEInfos,
    A: GGSWInfos,
    Module<BE>: PhantomModule<BE>,
{
    let candidates = vec![res_infos.glwe_layout(); WORD_BYTES];
    module.glwe_blind_selection_tmp_bytes(res_infos, &candidates, addr_infos)
}

/// Writes to `res` the loaded RAM word `word` rotated so that its byte
/// `addr & 3` is at byte 0.
///
/// The RAM read returns the whole aligned word at `addr >> 2`, and the byte and
/// halfword loads keep its byte or halfword 0. The rotation is selected by the
/// two least significant bits of the encrypted address, as the store path
/// selects the byte to splice. Rotating by `k` bytes moves byte `j >= k` to byte
/// `j - k`; the bytes below `k` wrap into byte slots `>= 4 - k`, which every
/// supported load (any byte, a halfword at offset 0, 1 or 2, a word at offset 0)
/// zeroes or overwrites.
pub(crate) fn align_loaded_word<BE: PhantomBackend>(
    module: &Module<BE>,
    res: &mut FheUint<AlignedBuf, u32, i64>,
    word: &FheUint<AlignedBuf, u32, i64>,
    addr: &FheUintPrepared<AlignedBuf, u32, BE>,
    scratch: &mut ScratchArena<'_, BE>,
) where
    Module<BE>: PhantomModule<BE>,
{
    assert!(
        scratch.available() >= align_loaded_word_tmp_bytes(module, &*res, addr),
        "align_loaded_word: insufficient scratch"
    );
    let log_gap: usize = module.log_n() - <u32 as UnsignedInteger>::LOG_BITS as usize;
    let mut candidates: Vec<FheUint<AlignedBuf, u32, i64>> = (0..WORD_BYTES)
        .map(|byte| {
            let mut candidate: FheUint<AlignedBuf, u32, i64> =
                FheUint::alloc_from_infos(module, word);
            // Byte `byte` starts at slot `bit_index(8 * byte) = byte`, as in `FheUint::get_byte`.
            let rot: i64 = (<u32 as UnsignedInteger>::bit_index(byte << 3) << log_gap) as i64;
            module.glwe_rotate(-rot, &mut candidate, word);
            candidate
        })
        .collect();
    let candidates_ref: HashMap<usize, &mut FheUint<AlignedBuf, u32, i64>> =
        candidates.iter_mut().enumerate().collect();
    module.glwe_blind_selection(0, WORD_OFFSET_BITS, res, candidates_ref, addr, scratch);
}
