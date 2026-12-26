use super::*;

static mut INITIALIZED : bool = false;

/*
 * input: NUMCELL * NUMCELL + 1(teban) + 1
 * hidden: 4 + 1
 * output: 1
 */
// static mut WEIGHT : Option<Vec<f32>> = None;
pub static mut WEIGHT : Option<weight::Weight> = None;
static mut ND_ROOT : Option<NodeBB> = None;

#[derive(Clone, Copy)]
pub struct Best {
    pub hyoka : f32,
    xy : u8,
}

impl std::fmt::Display for Best {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "h:{} {}", self.hyoka, self.pos())
    }
}

impl Best {
    pub fn new(hyoka : f32, xy : u8) -> Best {
        Best { hyoka, xy }
    }

    pub fn pos(&self) -> String {
        let (x, y) = self.to_xy();
        format!("{}{}",
            // if teban == bitboard::SENTE {
            //     bitboard::STONE_SENTE
            // } else {
            //     bitboard::STONE_GOTE
            // },
            bitboard::STR_SENTE.chars().nth(x as usize).unwrap(), y)
    }

    /**
     * # Returns
     * (0, 0) for PASS. Otherwise (1~8, 1~8)
     */
    pub fn to_xy(&self) -> (u8, u8) {
        if self.xy == bitboard::PASS {return (0, 0);}

        (self.xy % bitboard::NUMCELL as u8 + 1, self.xy / bitboard::NUMCELL as u8 + 1)
    }

    pub fn xypos(&self) -> u8 {
        self.xy
    }
}

pub struct NodeBB {
    pub child : Vec<NodeBB>,
    pub hyoka : Option<f32>,
    pub kyokumen : usize,
    pub best : Option<Best>,
    pub xy : u8,
    depth : u8,
    pub teban : i8,
}

pub fn init_weight() {
    unsafe {
        if INITIALIZED {
            return;
        }
    }

    let mut weight = weight::Weight::new();
    weight.init();

    unsafe {
        WEIGHT = Some(weight);
        ND_ROOT = Some(NodeBB::root(0));
        INITIALIZED = true;
    }
}

impl std::fmt::Display for NodeBB {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.dump())
    }
}

impl NodeBB {
    pub fn new(xy : u8, depth : u8, teban : i8) -> NodeBB {
        NodeBB {
            child : Vec::<NodeBB>::new(),
            hyoka : None,
            kyokumen : 1,
            best : None,
            xy,  // xy : x + y * bitboard::NUMCELL as u8,
            depth,
            teban,
        }
    }

    pub fn root(depth : u8) -> Self {
        NodeBB::new(0, depth, bitboard::NONE)
    }

    /**
     * Compare other's and self values.  
     * 
     * # Returns  
     * `true`: self is better than other's.  
     * `false`: self is equal to or worse than other's.  
     */
    fn is_better_than(&self, other : &NodeBB) -> bool {
        self.best.as_ref().unwrap().hyoka * self.teban as f32
                > other.best.as_ref().unwrap().hyoka * other.teban as f32
    }

    /**
     * # Returns  
     * better node.  
     */
    fn max<'a>(&'a self, other : &'a NodeBB) -> &'a NodeBB {
        if self.is_better_than(other) {self} else {other}
    }

    #[cfg(target_arch="x86_64")]
    fn evaluate(ban : &bitboard::BitBoard, wei : &weight::Weight) -> f32 {
        if ban.is_full() || ban.is_passpass() {
            return ban.countf32();
        }

        if cfg!(feature="nosimd") {
            wei.evaluatev12bb(ban)
        } else if cfg!(feature="avx") {
            wei.evaluatev12bb_simdavx(ban)
        } else {
            wei.evaluatev12bb_simd(ban)
        }
    }

    #[cfg(target_arch="aarch64")]
    fn evaluate(ban : &bitboard::BitBoard, wei : &weight::Weight) -> f32 {
        if ban.is_full() || ban.is_passpass() {
            return ban.countf32();
        }

        if cfg!(feature="nosimd") {
            wei.evaluatev12bb(ban)
        } else {
            wei.evaluatev12bb_simd_mul(ban)
        }
    }

    fn evalwtt(ban : &bitboard::BitBoard, wei : &weight::Weight, tt : &mut transptable::TranspositionTable) -> f32 {
        if cfg!(feature="withtt") {
            if let Some(val) = tt.check(ban) {
                val
            } else {
                let val = Self::evaluate(ban, wei) * ban.teban as f32;
                tt.append(ban, val, 0);
                val
            }
        } else {
            Self::evaluate(ban, wei) * ban.teban as f32
        }
    }

    #[allow(dead_code)]
    pub fn think_simple_gk_tt(ban : &bitboard::BitBoard, depth : u8, nd : &mut NodeBB,
            wei : &weight::Weight, tt : &mut transptable::TranspositionTable)
            -> Option<f32> {
        if depth == 0 {
            return None;
        }
        if ban.is_passpass() {
            return None;
        }
        // no more empty cells
        if ban.is_full() {
            return None;
        }

        let node = nd;

        let yomikiri = 13;
        let yose = 18;
        let nblank = ban.nblank();
        node.depth =
            if nblank < yomikiri {
                depth.max(yomikiri as u8)
            } else if nblank <= yose {
                depth + 2
            } else {
                depth
            };
        // eprintln!("- depth:{}, nblank:{nblank}", node.depth);

        let val = NodeBB::think_internal_tt(node, ban, wei, tt);
        // println!("hit:{}", tt.hit());
        let val = val * ban.teban as f32;
        node.hyoka = Some(val);

        node.hyoka
    }

    pub fn think_internal_tt(node:&mut NodeBB, ban : &bitboard::BitBoard, wei : &weight::Weight,
        tt : &mut transptable::TranspositionTable) -> f32 {
        let depth = node.depth;
        let fteban = ban.teban as f32;
        let teban = ban.teban;
        if ban.is_full() || ban.is_passpass() {
            // return Some(ban.countf32());
            return ban.countf32() * fteban;
        }
        #[cfg(feature="mate1")]
        if ban.is_last_n(1) {
            let (val, xy) = ban.move_mate1();
            if node.best.is_none() {
                node.best = Some(Best::new(val * fteban, xy));
            }
            return val * fteban;
        }
        if depth == 0 {
            return NodeBB::evalwtt(ban, wei, tt);
        }

        // let sum = 0;
        let moves = ban.genmove();

        // no more empty cells
        // if moves.is_none() {
        //     return Some(ban.countf32());
        // }
        let moves = moves.unwrap();

        node.child.reserve(moves.len());
        let mut maxval = -9999f32;
        for mv in moves {
            let newban = ban.r#move(mv).unwrap();
            node.child.push(NodeBB::new(mv, depth - 1, teban));
            let ch = node.child.last_mut().unwrap();
            let val = -NodeBB::think_internal_tt(ch, &newban, wei, tt);

            ch.hyoka = Some(val);
            node.kyokumen += ch.kyokumen;
            if maxval < val {
                maxval = val;
                node.best = Some(Best::new(val, mv));
                if cfg!(feature = "withtt") {
                    tt.update(&newban, val, depth);
                }
            } else {
                ch.release();
            }
        }
        maxval
    }

    pub fn think_ab_simple_gk_tt(ban : &bitboard::BitBoard, depth : u8, nd : &mut NodeBB,
            wei : &weight::Weight, tt : &mut transptable::TranspositionTable)
            -> Option<f32> {
        if depth == 0 {
            return None;
        }
        if ban.is_passpass() {
            return None;
        }
        // no more empty cells
        if ban.is_full() {
            return None;
        }

        let node = nd;

        let yomikiri = 13;
        let yose = 18;
        let nblank = ban.nblank();
        node.depth =
            if nblank < yomikiri {
                if depth < yomikiri as u8 {yomikiri as u8} else {depth}
            } else if nblank <= yose {
                depth + 2
            } else {
                depth
            };

        let alpha : f32 = -123456.7;
        let beta : f32 = 123456.7;
        let val =
            // NodeBB::think_internal_pvs_tt(
            NodeBB::think_internal_ab_failsoft(
                    node, ban, alpha, beta, wei, tt);
        let val = val * ban.teban as f32;
        node.hyoka = Some(val);

        node.hyoka
    }

    #[allow(dead_code)]
    pub fn think_mtdf(ban : &bitboard::BitBoard, depth : u8, node : &mut NodeBB,
            wei : &weight::Weight, tt : &mut transptable::TranspositionTable) -> Option<f32> {
        if depth == 0 {
            return None;
        }
        if ban.is_passpass() {
            return None;
        }
        
        let yomikiri = 13;
        let yose = 18;
        let nblank = ban.nblank();
        node.depth =
            if nblank < yomikiri {
                depth.max(yomikiri as u8)
            } else if nblank <= yose {
                depth + 2
            } else {
                depth
            };

        let mut upper = 123.4;  // up;
        let mut lower = -123.4;  // low;

        let mut f = 0f32;
        const EPS : f32 = 0.25;

        loop {
            let beta = if f == lower {f + EPS} else {f};
            f = Self::think_internal_ab_failsoft(node, ban, beta - EPS, beta, wei, tt);
            // println!("{f} {beta} {lower} {upper} ");
            if f < beta {
                upper = f;
            } else {
                lower = f;
            }
            if upper - lower <= EPS {break Some(f);}
        }
    }

    #[allow(dead_code)]
    pub fn think_internal_ab_failsoft(node:&mut NodeBB, ban : &bitboard::BitBoard, alpha : f32, beta : f32,
            wei : &weight::Weight, tt : &mut transptable::TranspositionTable) -> f32 {
        if ban.is_full() || ban.is_passpass() {
            return ban.countf32() * ban.teban as f32;
        }
        #[cfg(feature="mate1")]
        if ban.is_last_n(1) {
            let (val, xy) = ban.move_mate1();
            if node.best.is_none() {
                node.best = Some(Best::new(val * ban.teban as f32, xy));
            }
            return val * ban.teban as f32;
        }
        #[cfg(feature="withtt")]
        if let Some(tt_val) = tt.check_available(ban, node.depth) {
            return tt_val;
        }
        if node.depth == 0 {
            return NodeBB::evalwtt(ban, wei, tt);
        }

        let mut newalpha = alpha;
        let depth = node.depth;
        let teban = ban.teban;
        let moves = ban.genmove();

        // no more empty cells
        if moves.is_none() {
            panic!("moves.is_none() nblank == 0 should work!");
            // return -ban.countf32();
        }
        let moves = moves.unwrap();
        let mv_and_val = if moves.len() <= 1 {
            vec![(moves[0], -9999f32)]
        } else {
            // shallow search for move ordering.
            let fteban = teban as f32;
            let mut aval = moves.iter().enumerate().map(|(i, &mv)| {
                const D : u8 = 6;
                if depth < D {  // depth:1
                    let newban = ban.r#move(mv).unwrap();
                    let val = -NodeBB::evalwtt(&newban, wei, tt);
                    (mv, val)  // 候補手, 評価値
                } else {  // depth:2
                    let newban = ban.r#move(mv).unwrap();
                    let value = match newban.genmove() {
                        None => {
                            newban.countf32() * fteban
                        },
                        Some(mvs) => {
                            -mvs.iter().map(|&mv| {
                                    let newban2 = newban.r#move(mv).unwrap();
                                    -NodeBB::evalwtt(&newban2, wei, tt)
                                }
                            ).collect::<Vec<_>>().into_iter().reduce(f32::max).unwrap()
                        },
                    };
                    (mv, value)  // 候補手, 評価値
                }
            }).collect::<Vec<_>>();
            aval.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            aval
        };
        // println!("moves:{:?}", moves);
        node.child.reserve(moves.len());
        // let mut maxval = newalpha;
        let mut maxval = -9999.0;
        for (mv, _val) in mv_and_val {
        // for mv in moves {
            let newban = ban.r#move(mv).unwrap();
            let ch = if let Some(nd)
                = node.child.iter_mut().find(|n| n.xy == mv) {
                nd
            } else {
                node.child.push(NodeBB::new(mv, depth - 1, teban));
                node.child.last_mut().unwrap()
            };
            let val = -NodeBB::think_internal_ab_failsoft(
                        ch, &newban, -beta, -newalpha, wei, tt);
            ch.hyoka = Some(val);
            node.kyokumen += ch.kyokumen;
            if cfg!(feature="withtt") {
                tt.set(&newban, -val, depth - 1);
            }
            if newalpha < val {
                newalpha = val;
                node.best = Some(Best::new(val, mv));
            } else if node.best.is_none() {
                node.best = Some(Best::new(val, mv));
            } else {
                // ch.release();
            }
            if newalpha >= beta {
                // cut
                return newalpha;
            }
            if maxval < val {
                maxval = val;
            }
        }
        maxval  // fail-soft
        // newalpha  // fail-hard
    }

    #[allow(dead_code)]
    pub fn think_internal_pvs_tt(node:&mut NodeBB, ban : &bitboard::BitBoard, alpha : f32, beta : f32,
            wei : &weight::Weight, tt : &mut transptable::TranspositionTable) -> f32 {
        if ban.is_full() || ban.is_passpass() {
            return ban.countf32() * ban.teban as f32;
        }
        #[cfg(feature="withtt")]
        if let Some(tt_val) = tt.check_available(ban, node.depth) {
            return tt_val;
        }
        if node.depth == 0 {
            return NodeBB::evalwtt(ban, wei, tt);
        }

        let mut newalpha = alpha;
        let depth = node.depth;
        let teban = ban.teban;
        let moves = ban.genmove();

        // no more empty cells
        if moves.is_none() {
            panic!("moves.is_none() nblank == 0 should work!");
            // return -ban.countf32();
        }
        let mut moves = moves.unwrap();
        if moves.len() > 1 {
            // shallow search for move ordering.
            let fteban = teban as f32;
            let mut aval = moves.iter().enumerate().map(|(i, &mv)| {
                const D : u8 = 6;
                if depth < D {  // depth:1
                    let newban = ban.r#move(mv).unwrap();
                    let val = NodeBB::evalwtt(&newban, wei, tt);
                    (mv, -val)
                } else {  // depth:2
                    let newban = ban.r#move(mv).unwrap();
                    let value = match newban.genmove() {
                        None => {
                            newban.countf32() * fteban
                        },
                        Some(mvs) => {
                            -mvs.iter().map(|&mv| {
                                    let newban2 = newban.r#move(mv).unwrap();
                                    -NodeBB::evalwtt(&newban2, wei, tt)
                                }
                            ).collect::<Vec<_>>().into_iter().reduce(f32::max).unwrap()
                        },
                    };
                    (mv, value)
                }
            }).collect::<Vec<_>>();
            aval.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            // moves = aval.iter().map(|(i, _val)| moves[*i]).collect::<Vec<_>>();
            for (mv, &(av, _val)) in moves.iter_mut().zip(aval.iter()) {
                *mv = av;
            }
        }

        node.child.reserve(moves.len());
        let mv = moves[0];
        let newban = ban.r#move(mv).unwrap();
        let ch = if let Some(nd)
            = node.child.iter_mut().find(|n| n.xy == mv) {
            nd
        } else {
            node.child.push(NodeBB::new(mv, depth - 1, teban));
            node.child.last_mut().unwrap()
        };
        let val =
            -NodeBB::think_internal_pvs_tt(
                ch, &newban, -beta, -newalpha, wei, tt);
        ch.hyoka = Some(val);
        node.kyokumen += ch.kyokumen;
        node.best = Some(Best::new(val, mv));
        // if cfg!(feature="withtt") {
        //     tt.set(&newban, -val, depth - 1);
        // }
        if beta <= val {
            return val;
        }
        if newalpha < val {newalpha = val;}

        let mut maxval = val;
        for &mv in moves.iter().skip(1) {
            let newban = ban.r#move(mv).unwrap();
            let ch = if let Some(nd)
                = node.child.iter_mut().find(|n| n.xy == mv) {
                nd
            } else {
                node.child.push(NodeBB::new(mv, depth - 1, teban));
                node.child.last_mut().unwrap()
            };
            let val =
            {
                let val = -NodeBB::think_internal_pvs_tt(
                    ch, &newban, -newalpha - 0.1, -newalpha, wei, tt);
                if beta <= val {
                    val
                } else if newalpha >= val {
                    val
                } else {
                    -NodeBB::think_internal_pvs_tt(
                        ch, &newban, -beta, -val, wei, tt)
                }
            };
            ch.hyoka = Some(val);
            node.kyokumen += ch.kyokumen;
            // tt.set(&newban, -val, depth - 1);
            if newalpha < val {
                newalpha = val;
                node.best = Some(Best::new(val, mv));
            } else {
                // ch.release();
            }
            if beta <= val {
                // cut
                return val;
            }
            if maxval < val {
                maxval = val;
            }
        }
        maxval
    }

    fn release(&mut self) {
        self.child.clear();
    }

    pub fn x(&self) -> u8 {
        self.xy % bitboard::NUMCELL as u8
    }

    pub fn y(&self) -> u8 {
        self.xy / bitboard::NUMCELL as u8
    }

    pub fn to_xy(&self) -> String {
        if self.xy == bitboard::PASS {
            return String::from(
                if self.teban == bitboard::SENTE {"PS"} else {"ps"});
        }

        format!("{}{}",
            if self.teban == bitboard::SENTE {
                bitboard::STR_SENTE
            } else {
                bitboard::STR_GOTE
            }.chars().nth(self.x() as usize + 1).unwrap(),
            self.y() + 1)
    }

    pub fn best_order(&self) -> String {
        let mut ret = String::default();
        let mut n = self;

        loop {
            if let Some(nd) = n.best_child() {
                ret += &nd.to_xy();  // ex. A1
                n = nd;
            } else {
                return ret;
            }
        }
    }

    fn best_child(&self) -> Option<&NodeBB> {
        if let Some(best) = self.best {
            self.child.iter().find(|nd| {
                nd.xy == best.xy
            })
        } else {
            None
        }
    }

    pub fn dump(&self) -> String {
        format!("{} nodes. ", self.kyokumen) + &self.best_order()
    }

    #[allow(dead_code)]
    pub fn dumpv(&self) -> String {
        format!("val:{:?}, {} nodes. ", self.hyoka, self.kyokumen)
            + &self.best_order()
    }

    pub fn dumptree(&self, offset : usize, path : &str) -> Result<(), std::io::Error>{
        // let mut file = std::fs::File::open(path)?;
        let mut file = std::fs::File::create(path)?;
        file.write_all(
        format!("@startmindmap\n*{} root\n{}\n@endmindmap\n",
            "*".repeat(offset),
            &self.dumptree_sub(offset + 2)).as_bytes())?;

        Ok(())
    }

    pub fn dumptree_sub(&self, offset : usize) -> String {
        let mut ret = String::default();

        let xy = if let Some(best) = self.best.as_ref() {
            best.xypos()
        } else {
            99
        };
        for ch in self.child.iter() {
            let best = if ch.xy == xy {
                "!"
            } else { "" };
            ret += &format!("{} {}{} {:.1}\n",
                "*".repeat(offset), best, &ch.to_xy(), ch.hyoka.unwrap_or(-99f32));

            if !ch.child.is_empty() {
                ret += &ch.dumptree_sub(offset + 1);
            }
        }
        ret
    }

    /// # Returns
    /// vector of (BitBoard, hyoka)
    pub fn dump_all_nodes(&self, ban : &bitboard::BitBoard) -> Vec<(bitboard::BitBoard, f32)> {
        // let hyoka = self.best.as_ref().unwrap().hyoka;
        let hyoka = self.hyoka.unwrap();
        // let hyoka = self.hyoka.unwrap_or(-999f32);
        let mut ret = Vec::with_capacity(self.child.len() + 1);
        ret.push((ban.clone(), hyoka));
        if ban.is_last_n(2) || self.child.is_empty() {return ret;}

        for nd in self.child.iter() {
            if nd.hyoka.is_none() {continue;}

            let newban = ban.r#move(nd.xy).unwrap();
            ret.append(&mut nd.dump_all_nodes(&newban));
        }
        ret
    }
}

#[test]
fn test_nodebb() {
    let nodede = NodeBB::new(bitboard::cell(6, 5), 4, bitboard::NONE);
    let nodefg = NodeBB::new(bitboard::cell(8, 7), 4, bitboard::NONE);

    let mut nodebc = NodeBB::new(bitboard::cell(4, 3), 5, bitboard::NONE);
    nodebc.kyokumen = 3210;
    assert_eq!(nodebc.dumpv(), "val:None, 3210 nodes. ");

    let mut node9a = NodeBB::new(bitboard::cell(2, 1), 5, bitboard::SENTE);
    node9a.kyokumen = 4321;
    node9a.hyoka = Some(99.9);
    node9a.best = Some(Best::new(99.9, bitboard::cell(8, 7)));
    node9a.child.push(nodede);
    node9a.child.push(nodefg);
    assert_eq!(node9a.dumpv(), "val:Some(99.9), 4321 nodes. h7");

    let mut node56 = NodeBB::new(bitboard::cell(5, 6), 6, bitboard::NONE);
    node56.kyokumen = 6543;
    assert_eq!(node56.dumpv(), "val:None, 6543 nodes. ");

    let mut node78 = NodeBB::new(bitboard::cell(7, 8), 6, bitboard::NONE);
    node78.kyokumen = 5432;
    node78.hyoka = Some(99.9);
    node78.best = Some(Best::new(99.9, bitboard::cell(2, 1)));
    node78.child.push(nodebc);
    node78.child.push(node9a);
    assert_eq!(node78.dumpv(), "val:Some(99.9), 5432 nodes. B1h7");

    let mut node12 = NodeBB::new(bitboard::cell(1, 2), 7, bitboard::SENTE);
    node12.kyokumen = 8765;
    node12.child.push(node56);
    node12.hyoka = Some(99.9);
    node12.best = Some(Best::new(99.9, bitboard::cell(7, 8)));
    node12.child.push(node78);
    assert_eq!(node12.dumpv(), "val:Some(99.9), 8765 nodes. g8B1h7");

    let mut node34 = NodeBB::new(bitboard::cell(3, 4), 7, bitboard::GOTE);
    node34.kyokumen = 7654;
    assert_eq!(node34.dumpv(), "val:None, 7654 nodes. ");

    let mut node = NodeBB::new(bitboard::cell(99, 2), 8, bitboard::NONE);
    node.hyoka = Some(99.9);
    node.kyokumen = 9876;
    node.best = Some(Best::new(99.9, bitboard::cell(1, 2)));
    node.child.push(node12);
    node.child.push(node34);
    assert_eq!(node.dumpv(), "val:Some(99.9), 9876 nodes. A2g8B1h7");
}
