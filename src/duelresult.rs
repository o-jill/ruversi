use super::*;

const SENTE :usize = 0;
const GOTE :usize = 1;
const SENGO : usize = 2;

#[derive(Debug)]
pub struct DuelResult {
    pub win : [u32 ; SENGO],
    pub draw : [u32 ; SENGO],
    pub lose : [u32 ; SENGO],
    pub total : u32,
}

impl Default for DuelResult {
    fn default() -> Self {
        DuelResult::new()
    }
}

impl std::fmt::Display for DuelResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let twin = self.win[SENTE] + self.win[GOTE];
        let tdraw = self.draw[SENTE] + self.draw[GOTE];
        let tlose = self.lose[SENTE] + self.lose[GOTE];
        let tsen = self.win[SENTE] + self.lose[GOTE] + tdraw;
        let tgo = self.win[GOTE] + self.lose[SENTE] + tdraw;

        let winrate = self.winrate();
        let winrate100 = 100.0 * winrate;

        let (r, ci_min, ci_max) = self.elo();

        write!(f,
            r"total,win,draw,lose,balance-s,balance-g,winrate,R,95% min,95% max
{},{twin},{tdraw},{tlose},{tsen},{tgo},{winrate100:.2}%,{r:+.1},{ci_min:+.1},{ci_max:+.1}
ev1   ,win,draw,lose
ev1 @@,{},{},{}
ev1 [],{},{},{}",
            self.total,
            self.win[SENTE], self.draw[SENTE], self.lose[SENTE],
            self.win[GOTE], self.draw[GOTE], self.lose[GOTE])
    }
}

impl DuelResult {
    pub fn new() -> DuelResult {
        DuelResult {
            win : [0 ; SENGO],
            draw : [0 ; SENGO],
            lose : [0 ; SENGO],
            total : 0,
        }
    }

    /// # Returns
    ///   stats from opponent's point of view.
    pub fn opponent(&self) -> DuelResult {
        let mut ret = DuelResult {
            win : [0 ; SENGO],
            draw : [0 ; SENGO],
            lose : [0 ; SENGO],
            total : self.total,
        };
        ret.win[SENTE] = self.lose[GOTE];
        ret.win[GOTE] = self.lose[SENTE];
        ret.lose[SENTE] = self.win[GOTE];
        ret.lose[GOTE] = self.win[SENTE];
        ret.draw[SENTE] = self.draw[GOTE];
        ret.draw[GOTE] = self.draw[SENTE];

        ret
    }

    /// # Returns
    ///   new instance whose sen-go result was switched.
    #[allow(dead_code)]
    pub fn exchanged(&self) -> DuelResult {
        let mut ret = Self::new();
        ret.win[SENTE] = self.win[GOTE];
        ret.win[SENTE] = self.win[GOTE];
        ret.lose[SENTE] = self.win[GOTE];
        ret.lose[GOTE] = self.win[SENTE];
        ret.draw[GOTE] = self.win[SENTE];
        ret.draw[GOTE] = self.win[SENTE];
        ret
    }

    pub fn sresult(&mut self, winner : i8) {
        self.total += 1;
        match winner {
            kifu::SENTEWIN => {self.win[SENTE] += 1;},
            kifu::DRAW => {self.draw[SENTE] += 1;},
            kifu::GOTEWIN => {self.lose[SENTE] += 1;},
            _ => {}
        }
    }

    pub fn gresult(&mut self, winner : i8) {
        self.total += 1;
        match winner {
            kifu::SENTEWIN => {self.lose[GOTE] += 1;},
            kifu::DRAW => {self.draw[GOTE] += 1;},
            kifu::GOTEWIN => {self.win[GOTE] += 1;},
            _ => {}
        }
    }

    pub fn winrate(&self) -> f64 {
        let twin = (self.win[SENTE] + self.win[GOTE]) as f64;
        let tdraw = (self.draw[SENTE] + self.draw[GOTE]) as f64;
        (twin + tdraw * 0.5) / self.total as f64
    }

    /// calculate wilson score interval
    /// 
    /// # Arguments
    /// - `p` winning rate
    /// - `n` number of data
    /// - `z` z-value in z-test. ex.1.96
    /// 
    /// # Returns
    /// min and max wining rate.
    #[allow(dead_code)]
    fn wilson_score_interval(p : f64, n : f64, z : f64) -> (f64, f64) {
        let z2 = z * z;
        let t = z * 0.5 / n * (p * (1.0 - p) * 4.0 * n + z2).sqrt();
        let d = 1.0 + z2 / n;
        let w_min = (p + z2 * 0.5 / n - t) / d;
        let w_max = (p + z2 * 0.5 / n + t) / d;
        (w_min.max(0.0), w_max.min(1.0))
    }

    /// calculate elo rating and 95% confidence interval
    /// 
    pub fn elo(&self) -> (f64, f64, f64) {
        const ELO : f64 = 400f64;
        let winrate = self.winrate();

        let r = ELO * (winrate / (1.0 - winrate)).log10();

        let (err_margin_min, err_margin_max) = if self.total != 0 {
            let twin = (self.win[SENTE] + self.win[GOTE]) as f64;
            let tdraw = (self.draw[SENTE] + self.draw[GOTE]) as f64;
            let total = self.total as f64;
            let tlose = total - twin - tdraw;
            let p = winrate;
            let p05 = 0.5 - winrate;
            let p1 = 1.0 - winrate;
            // let se = (winrate * (1.0 - winrate) * self.total as f64).sqrt();
            let se_winrate = (p1 * p1 * twin + tlose * p * p + tdraw * p05 * p05).sqrt() / total;
            // let r_low = ELO * ((winrate - se_winrate) / (1.0 - winrate + se_winrate)).log10();
            // let r_high = ELO * ((winrate + se_winrate) / (1.0 - winrate - se_winrate)).log10();
            let wr_ci_min = (winrate - 1.96 * se_winrate).max(0.0);
            let wr_ci_max = (winrate + 1.96 * se_winrate).min(1.0);
            let r_min = ELO * (wr_ci_min / (1.0 - wr_ci_min)).log10();
            let r_max = ELO * (wr_ci_max / (1.0 - wr_ci_max)).log10();
            // ELO / std::f64::consts::LN_10 / se
            (r_min, r_max)
        } else {
            (0.0, 0.0)
        };

        (r, err_margin_min, err_margin_max)
    }

    // returns statistics.
    pub fn to_string_short(&self) -> String {
        if self.total == 0 {return "-,-,-,-%,R-".to_string();}

        let twin = self.win[SENTE] + self.win[GOTE];
        let tdraw = self.draw[SENTE] + self.draw[GOTE];
        let tlose = self.lose[SENTE] + self.lose[GOTE];

        let winrate = self.winrate();
        let winrate100 = 100.0 * winrate;

        let (r, _ci_min, _ci_max) = self.elo();

        format!("{twin},{tdraw},{tlose},{winrate100:.2}%,R{r:+.1}")
    }
}

#[test]
fn test_duel_result_1() {
    let dr = DuelResult::new();
    assert_eq!(dr.win, [0 ; SENGO]);
    assert_eq!(dr.lose, [0 ; SENGO]);
    assert_eq!(dr.draw, [0 ; SENGO]);
    assert_eq!(dr.total, 0);

    let mut dr = DuelResult::new();
    dr.win = [1, 2];
    dr.lose = [3, 4];
    dr.draw = [5, 6];
    dr.total = 21;
    let op = dr.opponent();
    assert_eq!(op.win, [4, 3]);
    assert_eq!(op.lose, [2, 1]);
    assert_eq!(op.draw, [6, 5]);
    assert_eq!(op.total, 21);
}

#[test]
fn test_duel_result_2() {
    let mut dr = DuelResult::new();
    dr.sresult(kifu::SENTEWIN);
    assert_eq!(dr.win[SENTE], 1);
    assert_eq!(dr.win[GOTE], 0);
    assert_eq!(dr.lose[SENTE], 0);
    assert_eq!(dr.lose[GOTE], 0);
    assert_eq!(dr.draw[SENTE], 0);
    assert_eq!(dr.draw[GOTE], 0);
    assert_eq!(dr.total, 1);

    let mut dr = DuelResult::new();
    dr.sresult(kifu::GOTEWIN);
    assert_eq!(dr.win[SENTE], 0);
    assert_eq!(dr.win[GOTE], 0);
    assert_eq!(dr.lose[SENTE], 1);
    assert_eq!(dr.lose[GOTE], 0);
    assert_eq!(dr.draw[SENTE], 0);
    assert_eq!(dr.draw[GOTE], 0);
    assert_eq!(dr.total, 1);
}

#[test]
fn test_duel_result_3() {
    let mut dr = DuelResult::new();
    dr.sresult(kifu::DRAW);
    assert_eq!(dr.win[SENTE], 0);
    assert_eq!(dr.win[GOTE], 0);
    assert_eq!(dr.lose[SENTE], 0);
    assert_eq!(dr.lose[GOTE], 0);
    assert_eq!(dr.draw[SENTE], 1);
    assert_eq!(dr.draw[GOTE], 0);
    assert_eq!(dr.total, 1);
}

#[test]
fn test_duel_result_4() {
    let mut dr = DuelResult::new();
    dr.gresult(kifu::SENTEWIN);
    assert_eq!(dr.win[SENTE], 0);
    assert_eq!(dr.win[GOTE], 0);
    assert_eq!(dr.lose[SENTE], 0);
    assert_eq!(dr.lose[GOTE], 1);
    assert_eq!(dr.draw[SENTE], 0);
    assert_eq!(dr.draw[GOTE], 0);
    assert_eq!(dr.total, 1);
}

#[test]
fn test_duel_result_5() {
    let mut dr = DuelResult::new();
    dr.gresult(kifu::GOTEWIN);
    assert_eq!(dr.win[SENTE], 0);
    assert_eq!(dr.win[GOTE], 1);
    assert_eq!(dr.lose[SENTE], 0);
    assert_eq!(dr.lose[GOTE], 0);
    assert_eq!(dr.draw[SENTE], 0);
    assert_eq!(dr.draw[GOTE], 0);
    assert_eq!(dr.total, 1);
}

#[test]
fn test_duel_result_6() {
    let mut dr = DuelResult::new();
    dr.gresult(kifu::DRAW);
    assert_eq!(dr.win[SENTE], 0);
    assert_eq!(dr.win[GOTE], 0);
    assert_eq!(dr.lose[SENTE], 0);
    assert_eq!(dr.lose[GOTE], 0);
    assert_eq!(dr.draw[SENTE], 0);
    assert_eq!(dr.draw[GOTE], 1);
    assert_eq!(dr.total, 1);
}

#[test]
fn test_duel_result_7() {
    let mut dr = DuelResult::new();
    dr.win[SENTE] = 2;
    dr.lose[SENTE] = 3;
    dr.draw[SENTE] = 4;
    dr.win[GOTE] = 3;
    dr.lose[GOTE] = 7;
    dr.draw[GOTE] = 16;
    dr.total = 35;
    assert!((dr.winrate() - 0.428571429).abs() < 0.0001);
    let (elo, margin_min, margin_max) = dr.elo();
    println!("elo:{elo}, mi: {margin_min}, ma: {margin_max}");
    assert!((elo - (-49.9755)).abs() < 0.0001);
    assert!((margin_min + 128.75995895).abs() < 0.0001);
    assert!((margin_max - 23.94242514).abs() < 0.0001);

    assert_eq!(
        dr.to_string(),
        r"total,win,draw,lose,balance-s,balance-g,winrate,R,95% min,95% max
35,5,20,10,29,26,42.86%,-50.0,-128.8,+23.9
ev1   ,win,draw,lose
ev1 @@,2,4,3
ev1 [],3,16,7");
}
