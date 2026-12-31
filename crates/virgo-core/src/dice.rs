use rand::Rng;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RollMode {
    #[default]
    Normal,
    Advantage,
    Disadvantage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiceExpr {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifier > 0 {
            write!(f, "{}d{}+{}", self.count, self.sides, self.modifier)
        } else if self.modifier < 0 {
            write!(f, "{}d{}{}", self.count, self.sides, self.modifier)
        } else {
            write!(f, "{}d{}", self.count, self.sides)
        }
    }
}

/// Parses standard dice notation such as "1d20", "2d4+2", "1d8-1", or plain integers like "4".
pub fn parse_dice_expr(raw: &str) -> Result<DiceExpr, String> {
    let s = raw.trim().to_ascii_lowercase().replace(' ', "");
    if s.is_empty() {
        return Err("Empty dice expression".to_string());
    }

    if !s.contains('d') {
        let flat = s
            .parse::<i32>()
            .map_err(|_| format!("Invalid dice expression '{raw}'"))?;
        return Ok(DiceExpr {
            count: 0,
            sides: 0,
            modifier: flat,
        });
    }

    let (count_str, rest) = s
        .split_once('d')
        .ok_or_else(|| format!("Invalid dice expression '{raw}'"))?;

    let count = if count_str.is_empty() {
        1
    } else {
        count_str
            .parse::<u32>()
            .map_err(|_| format!("Invalid dice count in '{raw}'"))?
    };

    if count == 0 || count > 100 {
        return Err(format!("Dice count out of range (1..=100) in '{raw}'"));
    }

    let (sides_str, modifier) = if let Some((l, r)) = rest.split_once('+') {
        let m = r
            .parse::<i32>()
            .map_err(|_| format!("Invalid positive modifier in '{raw}'"))?;
        (l, m)
    } else if let Some((l, r)) = rest.split_once('-') {
        let m = r
            .parse::<i32>()
            .map_err(|_| format!("Invalid negative modifier in '{raw}'"))?;
        (l, -m)
    } else {
        (rest, 0)
    };

    let sides = sides_str
        .parse::<u32>()
        .map_err(|_| format!("Invalid die sides in '{raw}'"))?;

    if sides < 2 || sides > 1000 {
        return Err(format!("Die sides out of range (2..=1000) in '{raw}'"));
    }

    Ok(DiceExpr {
        count,
        sides,
        modifier,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiceRollResult {
    pub label: String,
    pub expression: String,
    pub rolls: Vec<i32>,
    pub dropped: Vec<i32>,
    pub base_roll: i32,
    pub stat_modifier: i32,
    pub equip_bonus: i32,
    pub flat_modifier: i32,
    pub total: i32,
    pub target_dc: Option<i32>,
    pub success: Option<bool>,
    #[serde(default)]
    pub partial_success: bool,
    pub is_nat_20: bool,
    pub is_nat_1: bool,
    pub mode: RollMode,
}

pub fn roll_dice_expr(expr: &DiceExpr, label: &str) -> DiceRollResult {
    let mut rng = rand::thread_rng();
    let mut rolls = Vec::with_capacity(expr.count as usize);
    let mut sum = 0i32;
    for _ in 0..expr.count {
        let r = rng.gen_range(1..=expr.sides) as i32;
        rolls.push(r);
        sum += r;
    }
    let total = sum + expr.modifier;
    let is_d20 = expr.count == 1 && expr.sides == 20;
    DiceRollResult {
        label: label.to_string(),
        expression: expr.to_string(),
        is_nat_20: is_d20 && rolls.first() == Some(&20),
        is_nat_1: is_d20 && rolls.first() == Some(&1),
        rolls,
        dropped: Vec::new(),
        base_roll: sum,
        stat_modifier: 0,
        equip_bonus: 0,
        flat_modifier: expr.modifier,
        total,
        target_dc: None,
        success: None,
        partial_success: false,
        mode: RollMode::Normal,
    }
}

pub fn roll_d20_check(
    label: &str,
    stat_modifier: i32,
    equip_bonus: i32,
    target_dc: i32,
    mode: RollMode,
) -> DiceRollResult {
    let mut rng = rand::thread_rng();
    let r1 = rng.gen_range(1..=20);
    let (base_roll, rolls, dropped) = match mode {
        RollMode::Normal => (r1, vec![r1], vec![]),
        RollMode::Advantage => {
            let r2 = rng.gen_range(1..=20);
            if r1 >= r2 {
                (r1, vec![r1], vec![r2])
            } else {
                (r2, vec![r2], vec![r1])
            }
        }
        RollMode::Disadvantage => {
            let r2 = rng.gen_range(1..=20);
            if r1 <= r2 {
                (r1, vec![r1], vec![r2])
            } else {
                (r2, vec![r2], vec![r1])
            }
        }
    };

    let is_nat_20 = base_roll == 20;
    let is_nat_1 = base_roll == 1;
    let total = base_roll + stat_modifier + equip_bonus;
    let success = if is_nat_20 {
        true
    } else if is_nat_1 {
        false
    } else {
        total >= target_dc
    };
    let partial_success = !success && !is_nat_1 && total >= target_dc - 2;

    DiceRollResult {
        label: label.to_string(),
        expression: format!(
            "1d20{}{}",
            fmt_signed(stat_modifier),
            if equip_bonus != 0 {
                fmt_signed(equip_bonus)
            } else {
                String::new()
            }
        ),
        rolls,
        dropped,
        base_roll,
        stat_modifier,
        equip_bonus,
        flat_modifier: 0,
        total,
        target_dc: Some(target_dc),
        success: Some(success),
        partial_success,
        is_nat_20,
        is_nat_1,
        mode,
    }
}

pub fn fmt_signed(n: i32) -> String {
    if n >= 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_dice_expressions() {
        assert_eq!(
            parse_dice_expr("1d20+3").unwrap(),
            DiceExpr {
                count: 1,
                sides: 20,
                modifier: 3
            }
        );
        assert_eq!(
            parse_dice_expr("2d4-1").unwrap(),
            DiceExpr {
                count: 2,
                sides: 4,
                modifier: -1
            }
        );
        assert_eq!(
            parse_dice_expr("d8").unwrap(),
            DiceExpr {
                count: 1,
                sides: 8,
                modifier: 0
            }
        );
        assert_eq!(
            parse_dice_expr("5").unwrap(),
            DiceExpr {
                count: 0,
                sides: 0,
                modifier: 5
            }
        );
    }

    #[test]
    fn rejects_invalid_dice() {
        assert!(parse_dice_expr("").is_err());
        assert!(parse_dice_expr("0d6").is_err());
        assert!(parse_dice_expr("1d1").is_err());
        assert!(parse_dice_expr("abc").is_err());
    }

    #[test]
    fn d20_check_bounds_are_valid() {
        for _ in 0..50 {
            let res = roll_d20_check("STR", 2, 1, 13, RollMode::Advantage);
            assert!((1..=20).contains(&res.base_roll));
            assert_eq!(res.dropped.len(), 1);
            assert!(res.base_roll >= res.dropped[0]);
            assert_eq!(res.total, res.base_roll + 3);
        }
    }
}
