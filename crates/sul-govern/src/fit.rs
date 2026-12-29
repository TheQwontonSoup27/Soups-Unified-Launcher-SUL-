//! The in-game placement planner (D-195): where a model's parts sit while a game is running.
//!
//! The owner's rule: speed gives first, accuracy never silently. Moving parts of the model (and its memory of the
//! conversation, the "KV cache") from the graphics card into ordinary RAM and the processor costs speed, not accuracy, so it
//! is tried first. A smaller compressed variant or a squeezed KV cache can cost accuracy, so each is used only if its loss was
//! measured on the owner's PC, is inside his limit, and then he is told. If nothing is fast enough the job waits.
//!
//! Speed is an estimate: one token reads the model's weights and the KV cache once, so time per token is the bytes read from
//! the card over the card's memory speed plus the bytes read from RAM over RAM's speed. Real speed must be measured on his PC.

use std::cmp::Reverse;

pub const MAX_LAYERS: u16 = 256;
pub const MAX_VARIANTS: usize = 8;
const MAX_KV_KIB_PER_TOKEN: u32 = 65_536;
const MAX_CTX_TOKENS: u32 = 4_194_304;

/// How the KV cache is stored. Sizes follow ggml: f16 is 64 bytes per 32 values, q8_0 is 34 and q4_0 is 18.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KvType {
    F16,
    Q8,
    Q4,
}

impl KvType {
    pub const ALL: [KvType; 3] = [KvType::F16, KvType::Q8, KvType::Q4];

    const fn ratio(self) -> (u64, u64) {
        match self {
            KvType::F16 => (1, 1),
            KvType::Q8 => (17, 32),
            KvType::Q4 => (9, 32),
        }
    }
}

/// One prepared file of a model. `loss_permille` is the measured score drop against the normal setup, in tenths of a percent;
/// `None` means not measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variant {
    pub weights_mib: u32,
    pub loss_permille: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    layers: u16,
    overhead_mib: u32,
    kv_f16_kib_per_token: u32,
    kv_q8_loss: Option<u16>,
    kv_q4_loss: Option<u16>,
    variants: Vec<Variant>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("a model has 1 to 256 layers")]
    Layers,
    #[error("a model has 1 to 8 variants")]
    Variants,
    #[error("a variant has no weights")]
    NoWeights,
    #[error("the first variant is the normal setup, and its loss must be a measured 0")]
    NormalNotZero,
    #[error("the KV cache size per token must be 1 to 65536 KiB")]
    BadKv,
}

impl Model {
    pub fn new(
        layers: u16,
        overhead_mib: u32,
        kv_f16_kib_per_token: u32,
        kv_q8_loss: Option<u16>,
        kv_q4_loss: Option<u16>,
        variants: Vec<Variant>,
    ) -> Result<Self, ModelError> {
        if layers == 0 || layers > MAX_LAYERS {
            return Err(ModelError::Layers);
        }
        if variants.is_empty() || variants.len() > MAX_VARIANTS {
            return Err(ModelError::Variants);
        }
        if variants.iter().any(|v| v.weights_mib == 0) {
            return Err(ModelError::NoWeights);
        }
        if variants[0].loss_permille != Some(0) {
            return Err(ModelError::NormalNotZero);
        }
        if kv_f16_kib_per_token == 0 || kv_f16_kib_per_token > MAX_KV_KIB_PER_TOKEN {
            return Err(ModelError::BadKv);
        }
        Ok(Self {
            layers,
            overhead_mib,
            kv_f16_kib_per_token,
            kv_q8_loss,
            kv_q4_loss,
            variants,
        })
    }

    fn kv_loss(&self, kv: KvType) -> Option<u16> {
        match kv {
            KvType::F16 => Some(0),
            KvType::Q8 => self.kv_q8_loss,
            KvType::Q4 => self.kv_q4_loss,
        }
    }

    fn kv_mib(&self, kv: KvType, ctx_tokens: u32) -> u64 {
        let (n, d) = kv.ratio();
        let kib = (u64::from(self.kv_f16_kib_per_token) * u64::from(ctx_tokens) * n).div_ceil(d);
        kib.div_ceil(1024)
    }
}

/// What the caller allows. `gpu_mib` and `ram_mib` are what the game-first rules leave for this job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub gpu_mib: u32,
    pub ram_mib: u32,
    pub ctx_tokens: u32,
    pub gpu_mibps: u32,
    pub cpu_mibps: u32,
    /// Slowest acceptable speed, in tenths of a token per second.
    pub min_tps_x10: u32,
    /// Largest total measured loss the owner allows, in tenths of a percent.
    pub max_loss_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub variant: usize,
    pub kv: KvType,
    /// True: the KV cache sits with its layers on the card. False: all of it is in RAM.
    pub kv_on_gpu: bool,
    pub gpu_layers: u16,
    pub gpu_mib: u32,
    pub ram_mib: u32,
    pub tps_x10: u32,
    pub loss_permille: u16,
}

impl Plan {
    /// A plan that can lose accuracy must be told to the owner.
    pub fn needs_notice(&self) -> bool {
        self.loss_permille > 0
    }
}

/// Why the job must wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    BadInput,
    NoRoom,
    TooLossy,
    TooSlow,
}

/// The order plans are compared in: least loss, then fastest, then least card memory, then least RAM. A tie after that keeps the
/// first one found, and the search goes by variant, KV type (f16 first), KV with its layers before KV in RAM, and fewer card
/// layers first, so the result is the same every time.
type Rank = (u16, Reverse<u32>, u32, u32);

pub fn plan(model: &Model, b: &Budget) -> Result<Plan, Why> {
    if b.gpu_mibps == 0 || b.cpu_mibps == 0 || b.ctx_tokens == 0 || b.ctx_tokens > MAX_CTX_TOKENS {
        return Err(Why::BadInput);
    }
    let layers = u64::from(model.layers);
    let (mut fits, mut allowed) = (false, false);
    let mut best: Option<(Rank, Plan)> = None;
    for (vi, v) in model.variants.iter().enumerate() {
        for kv in KvType::ALL {
            let kv_total = model.kv_mib(kv, b.ctx_tokens);
            for kv_on_gpu in [true, false] {
                for g in 0..=model.layers {
                    let gl = u64::from(g);
                    let w = u64::from(v.weights_mib);
                    let w_gpu = (w * gl).div_ceil(layers);
                    let w_cpu = w - w_gpu;
                    let kv_gpu = if kv_on_gpu {
                        (kv_total * gl).div_ceil(layers)
                    } else {
                        0
                    };
                    let kv_cpu = kv_total - kv_gpu;
                    let overhead = if g > 0 {
                        u64::from(model.overhead_mib)
                    } else {
                        0
                    };
                    let gpu_need = overhead + w_gpu + kv_gpu;
                    let ram_need = w_cpu + kv_cpu;
                    if gpu_need > u64::from(b.gpu_mib) || ram_need > u64::from(b.ram_mib) {
                        continue;
                    }
                    fits = true;
                    let loss = match (v.loss_permille, model.kv_loss(kv)) {
                        (Some(a), Some(c)) => a.saturating_add(c),
                        _ => continue,
                    };
                    if loss > b.max_loss_permille {
                        continue;
                    }
                    allowed = true;
                    let t_us = ((w_gpu + kv_gpu) * 1_000_000).div_ceil(u64::from(b.gpu_mibps))
                        + ((w_cpu + kv_cpu) * 1_000_000).div_ceil(u64::from(b.cpu_mibps));
                    // `t_us` is at least 1: a variant has weights, and a part of a MiB rounds up to a whole microsecond.
                    let tps_x10 = (10_000_000 / t_us) as u32;
                    if tps_x10 < b.min_tps_x10 {
                        continue;
                    }
                    let plan = Plan {
                        variant: vi,
                        kv,
                        kv_on_gpu,
                        gpu_layers: g,
                        gpu_mib: gpu_need as u32,
                        ram_mib: ram_need as u32,
                        tps_x10,
                        loss_permille: loss,
                    };
                    let key = (loss, Reverse(tps_x10), plan.gpu_mib, plan.ram_mib);
                    if best.as_ref().is_none_or(|(k, _)| key < *k) {
                        best = Some((key, plan));
                    }
                }
            }
        }
    }
    match best {
        Some((_, p)) => Ok(p),
        None if !fits => Err(Why::NoRoom),
        None if !allowed => Err(Why::TooLossy),
        None => Err(Why::TooSlow),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(weights_mib: u32, loss: Option<u16>) -> Variant {
        Variant {
            weights_mib,
            loss_permille: loss,
        }
    }

    /// 10 layers, 100 MiB of working buffers, 1 KiB of KV cache per token, one variant of 1,000 MiB.
    fn tiny() -> Model {
        Model::new(10, 100, 1, Some(3), Some(9), vec![v(1000, Some(0))]).unwrap()
    }

    fn budget() -> Budget {
        Budget {
            gpu_mib: 2000,
            ram_mib: 0,
            ctx_tokens: 1024,
            gpu_mibps: 1_000_000,
            cpu_mibps: 1000,
            min_tps_x10: 0,
            max_loss_permille: 10,
        }
    }

    #[test]
    fn everything_on_the_card_when_it_fits() {
        let p = plan(&tiny(), &budget()).unwrap();
        assert_eq!(
            (p.variant, p.kv, p.kv_on_gpu, p.gpu_layers),
            (0, KvType::F16, true, 10)
        );
        assert_eq!(
            (p.gpu_mib, p.ram_mib, p.tps_x10, p.loss_permille),
            (1101, 0, 9990, 0)
        );
        assert!(!p.needs_notice());
    }

    #[test]
    fn a_short_card_moves_the_rest_to_ram_without_loss() {
        let b = Budget {
            gpu_mib: 600,
            ram_mib: 2000,
            ..budget()
        };
        let p = plan(&tiny(), &b).unwrap();
        // 5 layers fit only with the KV cache in RAM: 100 + 500 = 600; with it on the card it would need 601.
        assert_eq!(
            (p.gpu_layers, p.kv_on_gpu, p.gpu_mib, p.ram_mib, p.tps_x10),
            (5, false, 600, 501, 19)
        );
        assert_eq!(p.loss_permille, 0);
    }

    #[test]
    fn card_size_boundaries() {
        let at = |gpu_mib| {
            let b = Budget {
                gpu_mib,
                ram_mib: 2000,
                cpu_mibps: 100_000,
                ..budget()
            };
            plan(&tiny(), &b).unwrap()
        };
        let p = at(199);
        assert_eq!((p.gpu_layers, p.gpu_mib), (0, 0));
        let p = at(200);
        assert_eq!((p.gpu_layers, p.kv_on_gpu, p.gpu_mib), (1, false, 200));
        let p = at(201);
        assert_eq!((p.gpu_layers, p.kv_on_gpu, p.gpu_mib), (1, true, 201));
    }

    #[test]
    fn equal_speed_spares_the_card_then_ram() {
        // Both options run at 1.1 tokens a second: the one that leaves a MiB of the card free wins.
        let b = Budget {
            gpu_mib: 201,
            ram_mib: 2000,
            ..budget()
        };
        let p = plan(&tiny(), &b).unwrap();
        assert_eq!(
            (p.gpu_layers, p.kv_on_gpu, p.gpu_mib, p.tps_x10),
            (1, false, 200, 11)
        );
        // Two lossless files run at the same speed: the one that uses less RAM wins, though it comes second.
        let m = Model::new(
            10,
            0,
            1,
            None,
            None,
            vec![v(1001, Some(0)), v(1000, Some(0))],
        )
        .unwrap();
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            ..budget()
        };
        let p = plan(&m, &b).unwrap();
        assert_eq!((p.variant, p.ram_mib, p.tps_x10), (1, 1001, 9));
    }

    #[test]
    fn a_full_tie_keeps_the_first_in_search_order() {
        let m = Model::new(
            10,
            0,
            1,
            None,
            None,
            vec![v(1000, Some(0)), v(1000, Some(0))],
        )
        .unwrap();
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            ..budget()
        };
        assert_eq!(plan(&m, &b).unwrap().variant, 0);
    }

    #[test]
    fn no_card_at_all_runs_on_the_processor() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            ..budget()
        };
        let p = plan(&tiny(), &b).unwrap();
        // Working buffers are not counted when no layer is on the card. The tie between "KV with its layers" and "KV in RAM"
        // is settled the same way every time: with its layers.
        assert_eq!(
            (p.gpu_layers, p.gpu_mib, p.ram_mib, p.kv_on_gpu, p.tps_x10),
            (0, 0, 1001, true, 9)
        );
    }

    #[test]
    fn no_room_when_neither_card_nor_ram_can_hold_it() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 1000,
            ..budget()
        };
        assert_eq!(plan(&tiny(), &b), Err(Why::NoRoom));
    }

    #[test]
    fn speed_floor_boundary() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            gpu_mibps: 1,
            cpu_mibps: 1_000_000,
            ..budget()
        };
        assert_eq!(
            plan(
                &tiny(),
                &Budget {
                    min_tps_x10: 9990,
                    ..b
                }
            )
            .unwrap()
            .tps_x10,
            9990
        );
        assert_eq!(
            plan(
                &tiny(),
                &Budget {
                    min_tps_x10: 9991,
                    ..b
                }
            ),
            Err(Why::TooSlow)
        );
    }

    fn two(loss: Option<u16>, second: u32) -> Model {
        Model::new(
            10,
            100,
            1,
            None,
            None,
            vec![v(1000, Some(0)), v(second, loss)],
        )
        .unwrap()
    }

    #[test]
    fn a_measured_smaller_variant_is_used_only_when_lossless_is_too_slow_and_the_owner_is_told() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            min_tps_x10: 15,
            ..budget()
        };
        let p = plan(&two(Some(8), 500), &b).unwrap();
        assert_eq!((p.variant, p.loss_permille, p.tps_x10), (1, 8, 19));
        assert!(p.needs_notice());
    }

    #[test]
    fn lossless_wins_even_when_slower() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            ..budget()
        };
        let p = plan(&two(Some(5), 500), &b).unwrap();
        assert_eq!((p.variant, p.loss_permille, p.tps_x10), (0, 0, 9));
    }

    #[test]
    fn unmeasured_or_over_limit_loss_is_never_used() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 600,
            ..budget()
        };
        assert_eq!(plan(&two(None, 500), &b), Err(Why::TooLossy));
        assert_eq!(plan(&two(Some(11), 500), &b), Err(Why::TooLossy));
        assert_eq!(plan(&two(Some(10), 500), &b).unwrap().loss_permille, 10);
    }

    fn big_kv() -> Model {
        Model::new(10, 0, 1024, Some(3), Some(9), vec![v(100, Some(0))]).unwrap()
    }

    #[test]
    fn a_squeezed_kv_cache_is_chosen_by_least_loss() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 1100,
            cpu_mibps: 1_000_000,
            ..budget()
        };
        let p = plan(&big_kv(), &b).unwrap();
        assert_eq!((p.kv, p.loss_permille, p.ram_mib), (KvType::Q8, 3, 644));
        assert!(p.needs_notice());
        let b2 = Budget {
            max_loss_permille: 2,
            ..b
        };
        assert_eq!(plan(&big_kv(), &b2), Err(Why::TooLossy));
        let b3 = Budget {
            max_loss_permille: 8,
            ..b
        };
        assert_eq!(plan(&big_kv(), &b3).unwrap().kv, KvType::Q8);
    }

    #[test]
    fn a_loss_of_one_still_needs_a_notice() {
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 2000,
            min_tps_x10: 15,
            ..budget()
        };
        let p = plan(&two(Some(1), 500), &b).unwrap();
        assert_eq!(p.loss_permille, 1);
        assert!(p.needs_notice());
    }

    #[test]
    fn losses_add_without_wrapping() {
        let m = Model::new(
            10,
            0,
            1024,
            Some(1),
            None,
            vec![v(5000, Some(0)), v(100, Some(65535))],
        )
        .unwrap();
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 700,
            cpu_mibps: 1_000_000,
            max_loss_permille: u16::MAX,
            ..budget()
        };
        let p = plan(&m, &b).unwrap();
        assert_eq!((p.kv, p.loss_permille), (KvType::Q8, 65535));
        assert!(p.needs_notice());
    }

    #[test]
    fn tiny_models_never_take_zero_time() {
        let m = Model::new(1, 0, 1, None, None, vec![v(1, Some(0))]).unwrap();
        let on_card = Budget {
            gpu_mib: 100,
            ram_mib: 0,
            ctx_tokens: 1,
            gpu_mibps: 4_000_000,
            ..budget()
        };
        assert_eq!(plan(&m, &on_card).unwrap().tps_x10, 10_000_000);
        let in_ram = Budget {
            gpu_mib: 0,
            ram_mib: 100,
            ctx_tokens: 1,
            cpu_mibps: 4_000_000,
            ..budget()
        };
        assert_eq!(plan(&m, &in_ram).unwrap().tps_x10, 10_000_000);
    }

    #[test]
    fn losses_add_up() {
        let m = Model::new(
            10,
            0,
            1024,
            Some(6),
            None,
            vec![v(5000, Some(0)), v(100, Some(4))],
        )
        .unwrap();
        let b = Budget {
            gpu_mib: 0,
            ram_mib: 700,
            cpu_mibps: 1_000_000,
            ..budget()
        };
        assert_eq!(plan(&m, &b).unwrap().loss_permille, 10);
        assert_eq!(
            plan(
                &m,
                &Budget {
                    max_loss_permille: 9,
                    ..b
                }
            ),
            Err(Why::TooLossy)
        );
    }

    #[test]
    fn kv_sizes_round_up_and_follow_ggml_block_sizes() {
        let m = Model::new(1, 0, 1, None, None, vec![v(1, Some(0))]).unwrap();
        assert_eq!(m.kv_mib(KvType::F16, 1024), 1);
        assert_eq!(m.kv_mib(KvType::F16, 1025), 2);
        assert_eq!(m.kv_mib(KvType::Q8, 1025), 1);
        assert_eq!(m.kv_mib(KvType::Q8, 2048), 2); // 2048 * 17 / 32 = 1088 KiB
        assert_eq!(m.kv_mib(KvType::Q4, 1025), 1);
        let big = Model::new(1, 0, 1024, None, None, vec![v(1, Some(0))]).unwrap();
        assert_eq!(big.kv_mib(KvType::Q8, 1024), 544);
        assert_eq!(big.kv_mib(KvType::Q4, 1024), 288);
        // Rounding up at both steps: 1,928 tokens of q8 are 1,024.25 KiB, and 3,641 tokens of q4 are 1,024.03 KiB.
        assert_eq!(m.kv_mib(KvType::Q8, 1928), 2);
        assert_eq!(m.kv_mib(KvType::Q4, 3641), 2);
    }

    #[test]
    fn the_split_of_weights_rounds_toward_the_card_and_sums() {
        let m = Model::new(10, 0, 1, None, None, vec![v(1001, Some(0))]).unwrap();
        let b = Budget {
            gpu_mib: 501,
            ram_mib: 2000,
            ..budget()
        };
        let p = plan(&m, &b).unwrap();
        // 5 of 10 layers: 501 MiB on the card (500.5 rounded up), 500 in RAM, plus the 1 MiB KV cache.
        assert_eq!(
            (p.gpu_layers, p.kv_on_gpu, p.gpu_mib, p.ram_mib),
            (5, false, 501, 501)
        );
    }

    #[test]
    fn bad_input_is_refused() {
        let m = tiny();
        assert_eq!(
            plan(
                &m,
                &Budget {
                    gpu_mibps: 0,
                    ..budget()
                }
            ),
            Err(Why::BadInput)
        );
        assert_eq!(
            plan(
                &m,
                &Budget {
                    cpu_mibps: 0,
                    ..budget()
                }
            ),
            Err(Why::BadInput)
        );
        assert_eq!(
            plan(
                &m,
                &Budget {
                    ctx_tokens: 0,
                    ..budget()
                }
            ),
            Err(Why::BadInput)
        );
        assert_eq!(
            plan(
                &m,
                &Budget {
                    ctx_tokens: 4_194_305,
                    ..budget()
                }
            ),
            Err(Why::BadInput)
        );
        // The largest context is accepted as input (this model then does not fit, which is a different answer).
        let at_max = Budget {
            ctx_tokens: 4_194_304,
            ..budget()
        };
        assert_eq!(plan(&m, &at_max), Err(Why::NoRoom));
    }

    #[test]
    fn a_model_is_checked_on_the_way_in() {
        let ok = vec![v(1, Some(0))];
        assert_eq!(
            Model::new(0, 0, 1, None, None, ok.clone()),
            Err(ModelError::Layers)
        );
        assert_eq!(
            Model::new(257, 0, 1, None, None, ok.clone()),
            Err(ModelError::Layers)
        );
        assert!(Model::new(256, 0, 1, None, None, ok.clone()).is_ok());
        assert_eq!(
            Model::new(1, 0, 1, None, None, vec![]),
            Err(ModelError::Variants)
        );
        assert_eq!(
            Model::new(1, 0, 1, None, None, vec![v(1, Some(0)); 9]),
            Err(ModelError::Variants)
        );
        assert!(Model::new(1, 0, 1, None, None, vec![v(1, Some(0)); 8]).is_ok());
        assert_eq!(
            Model::new(1, 0, 1, None, None, vec![v(0, Some(0))]),
            Err(ModelError::NoWeights)
        );
        assert_eq!(
            Model::new(1, 0, 1, None, None, vec![v(1, Some(0)), v(0, None)]),
            Err(ModelError::NoWeights)
        );
        assert_eq!(
            Model::new(1, 0, 1, None, None, vec![v(1, Some(1))]),
            Err(ModelError::NormalNotZero)
        );
        assert_eq!(
            Model::new(1, 0, 1, None, None, vec![v(1, None)]),
            Err(ModelError::NormalNotZero)
        );
        assert_eq!(
            Model::new(1, 0, 0, None, None, ok.clone()),
            Err(ModelError::BadKv)
        );
        assert_eq!(
            Model::new(1, 0, 65_537, None, None, ok.clone()),
            Err(ModelError::BadKv)
        );
        assert!(Model::new(1, 0, 65_536, None, None, ok).is_ok());
    }
}
