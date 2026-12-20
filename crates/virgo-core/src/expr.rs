use crate::models::{EquipmentSlot, FlagValue, InventoryEntry, StatBlock, StatKind};
use std::collections::BTreeMap;

/// Read-only view passed to the condition DSL evaluator.
pub struct EvalContext<'a> {
    pub flags: &'a BTreeMap<String, FlagValue>,
    pub stats: &'a StatBlock,
    pub inventory: &'a [InventoryEntry],
    pub equipment: &'a BTreeMap<EquipmentSlot, String>,
    pub hp: i32,
    pub max_hp: i32,
    pub ac: i32,
    pub gold: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Bool(bool),
    Num(i64),
    Str(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Ident(String),
    Num(i64),
    Str(String),
    Bool(bool),
    Eq,
    Neq,
    Gte,
    Lte,
    Gt,
    Lt,
    And,
    Or,
    Not,
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            '=' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Eq);
                    i += 2;
                } else {
                    return Err("Expected '==' (got single '=')".to_string());
                }
            }
            '!' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Neq);
                    i += 2;
                } else {
                    tokens.push(Token::Not);
                    i += 1;
                }
            }
            '>' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Gte);
                    i += 2;
                } else {
                    tokens.push(Token::Gt);
                    i += 1;
                }
            }
            '<' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Lte);
                    i += 2;
                } else {
                    tokens.push(Token::Lt);
                    i += 1;
                }
            }
            '&' => {
                if chars.get(i + 1) == Some(&'&') {
                    tokens.push(Token::And);
                    i += 2;
                } else {
                    return Err("Expected '&&' (got single '&')".to_string());
                }
            }
            '|' => {
                if chars.get(i + 1) == Some(&'|') {
                    tokens.push(Token::Or);
                    i += 2;
                } else {
                    return Err("Expected '||' (got single '|')".to_string());
                }
            }
            '"' | '\'' => {
                let quote = c;
                i += 1;
                let mut s = String::new();
                while i < chars.len() && chars[i] != quote {
                    s.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err("Unterminated string literal".to_string());
                }
                i += 1;
                tokens.push(Token::Str(s));
            }
            '-' if chars.get(i + 1).is_some_and(|ch| ch.is_ascii_digit()) => {
                let start = i;
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let n = raw
                    .parse::<i64>()
                    .map_err(|_| format!("Invalid number '{raw}'"))?;
                tokens.push(Token::Num(n));
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let n = raw
                    .parse::<i64>()
                    .map_err(|_| format!("Invalid number '{raw}'"))?;
                tokens.push(Token::Num(n));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                {
                    i += 1;
                }
                let ident: String = chars[start..i].iter().collect();
                match ident.as_str() {
                    "true" => tokens.push(Token::Bool(true)),
                    "false" => tokens.push(Token::Bool(false)),
                    _ => tokens.push(Token::Ident(ident)),
                }
            }
            other => return Err(format!("Unexpected character '{other}'")),
        }
    }

    Ok(tokens)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    ctx: Option<&'a EvalContext<'a>>,
    referenced_flags: Vec<String>,
    referenced_items: Vec<String>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_or(&mut self) -> Result<Value, String> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Some(Token::Or)) {
            self.next();
            let right = self.parse_and()?;
            left = Value::Bool(as_bool(&left)? || as_bool(&right)?);
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Value, String> {
        let mut left = self.parse_cmp()?;
        while matches!(self.peek(), Some(Token::And)) {
            self.next();
            let right = self.parse_cmp()?;
            left = Value::Bool(as_bool(&left)? && as_bool(&right)?);
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Value, String> {
        let left = self.parse_unary()?;
        let op = match self.peek() {
            Some(Token::Eq) => Some(Token::Eq),
            Some(Token::Neq) => Some(Token::Neq),
            Some(Token::Gte) => Some(Token::Gte),
            Some(Token::Lte) => Some(Token::Lte),
            Some(Token::Gt) => Some(Token::Gt),
            Some(Token::Lt) => Some(Token::Lt),
            _ => None,
        };
        if let Some(op) = op {
            self.next();
            let right = self.parse_unary()?;
            if self.ctx.is_none() {
                return Ok(Value::Bool(true));
            }
            let res = match op {
                Token::Eq => left == right,
                Token::Neq => left != right,
                Token::Gte => as_num(&left)? >= as_num(&right)?,
                Token::Lte => as_num(&left)? <= as_num(&right)?,
                Token::Gt => as_num(&left)? > as_num(&right)?,
                Token::Lt => as_num(&left)? < as_num(&right)?,
                _ => unreachable!(),
            };
            Ok(Value::Bool(res))
        } else {
            Ok(left)
        }
    }

    fn parse_unary(&mut self) -> Result<Value, String> {
        if matches!(self.peek(), Some(Token::Not)) {
            self.next();
            let val = self.parse_unary()?;
            if self.ctx.is_none() {
                return Ok(Value::Bool(true));
            }
            return Ok(Value::Bool(!as_bool(&val)?));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Value, String> {
        match self.next() {
            Some(Token::Bool(b)) => Ok(Value::Bool(b)),
            Some(Token::Num(n)) => Ok(Value::Num(n)),
            Some(Token::Str(s)) => Ok(Value::Str(s)),
            Some(Token::Ident(id)) => self.resolve_ident(&id),
            Some(Token::LParen) => {
                let inner = self.parse_or()?;
                match self.next() {
                    Some(Token::RParen) => Ok(inner),
                    _ => Err("Expected closing ')'".to_string()),
                }
            }
            Some(other) => Err(format!("Unexpected token: {other:?}")),
            None => Err("Unexpected end of expression".to_string()),
        }
    }

    fn resolve_ident(&mut self, id: &str) -> Result<Value, String> {
        if let Some(flag_id) = id.strip_prefix("flag.") {
            self.referenced_flags.push(flag_id.to_string());
            if let Some(ctx) = self.ctx {
                return Ok(match ctx.flags.get(flag_id) {
                    Some(FlagValue::Bool(b)) => Value::Bool(*b),
                    Some(FlagValue::Number(n)) => Value::Num(*n),
                    Some(FlagValue::String(s)) => Value::Str(s.clone()),
                    None => Value::Bool(false),
                });
            }
            return Ok(Value::Bool(true));
        }

        if let Some(item_id) = id.strip_prefix("item.") {
            self.referenced_items.push(item_id.to_string());
            if let Some(ctx) = self.ctx {
                let qty: u32 = ctx
                    .inventory
                    .iter()
                    .filter(|e| e.item_id == item_id)
                    .map(|e| e.quantity)
                    .sum();
                return Ok(Value::Num(qty as i64));
            }
            return Ok(Value::Num(0));
        }

        if let Some(item_id) = id.strip_prefix("equipped.") {
            self.referenced_items.push(item_id.to_string());
            if let Some(ctx) = self.ctx {
                let is_eq = ctx.equipment.values().any(|v| v == item_id);
                return Ok(Value::Bool(is_eq));
            }
            return Ok(Value::Bool(true));
        }

        if let Some(stat_str) = id.strip_prefix("stat.") {
            let kind = StatKind::from_str_insensitive(stat_str)
                .ok_or_else(|| format!("Unknown stat '{stat_str}'"))?;
            return Ok(Value::Num(self.ctx.map_or(10, |c| c.stats.get(kind) as i64)));
        }

        if let Some(stat_str) = id.strip_prefix("mod.") {
            let kind = StatKind::from_str_insensitive(stat_str)
                .ok_or_else(|| format!("Unknown stat '{stat_str}'"))?;
            return Ok(Value::Num(
                self.ctx.map_or(0, |c| c.stats.get_mod(kind) as i64),
            ));
        }

        match id {
            "hp" => Ok(Value::Num(self.ctx.map_or(10, |c| c.hp as i64))),
            "max_hp" => Ok(Value::Num(self.ctx.map_or(10, |c| c.max_hp as i64))),
            "ac" => Ok(Value::Num(self.ctx.map_or(10, |c| c.ac as i64))),
            "gold" => Ok(Value::Num(self.ctx.map_or(0, |c| c.gold))),
            _ => Err(format!("Unknown identifier '{id}' in condition")),
        }
    }
}

fn as_bool(v: &Value) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Num(n) => Ok(*n != 0),
        Value::Str(s) => Ok(!s.is_empty()),
    }
}

fn as_num(v: &Value) -> Result<i64, String> {
    match v {
        Value::Num(n) => Ok(*n),
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        Value::Str(s) => s
            .parse::<i64>()
            .map_err(|_| format!("Cannot compare string '{s}' numerically")),
    }
}

/// Evaluates a condition DSL expression against the current game state.
pub fn eval_condition(expr: &str, ctx: &EvalContext<'_>) -> Result<bool, String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Ok(true);
    }
    let tokens = tokenize(trimmed)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        ctx: Some(ctx),
        referenced_flags: Vec::new(),
        referenced_items: Vec::new(),
    };
    let val = parser.parse_or()?;
    if parser.pos < parser.tokens.len() {
        return Err("Unexpected trailing tokens in condition".to_string());
    }
    as_bool(&val)
}

/// Validates syntax and extracts referenced `flag.*` and `item.*` identifiers.
pub fn validate_condition(expr: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let tokens = tokenize(trimmed)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        ctx: None,
        referenced_flags: Vec::new(),
        referenced_items: Vec::new(),
    };
    let _ = parser.parse_or()?;
    if parser.pos < parser.tokens.len() {
        return Err("Unexpected trailing tokens in condition".to_string());
    }
    Ok((parser.referenced_flags, parser.referenced_items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_compound_conditions() {
        let mut flags = BTreeMap::new();
        flags.insert("gate_bribed".to_string(), FlagValue::Bool(false));
        flags.insert("faction_iron_trust".to_string(), FlagValue::Number(2));

        let stats = StatBlock {
            str_stat: 15,
            ..Default::default()
        };
        let inventory = vec![InventoryEntry {
            item_id: "broken_signet".to_string(),
            quantity: 1,
        }];
        let equipment = BTreeMap::new();

        let ctx = EvalContext {
            flags: &flags,
            stats: &stats,
            inventory: &inventory,
            equipment: &equipment,
            hp: 20,
            max_hp: 24,
            ac: 14,
            gold: 25,
        };

        assert!(eval_condition("gold >= 10 && flag.gate_bribed == false", &ctx).unwrap());
        assert!(eval_condition("item.broken_signet >= 1 && mod.STR >= 2", &ctx).unwrap());
        assert!(!eval_condition("gold >= 50 || flag.faction_iron_trust > 5", &ctx).unwrap());
        assert!(eval_condition("!flag.gate_bribed && (hp > 10 || ac >= 15)", &ctx).unwrap());
    }

    #[test]
    fn extracts_flags_and_items() {
        let (flags, items) =
            validate_condition("flag.met_varek == true && item.torch >= 1 && equipped.sword")
                .unwrap();
        assert_eq!(flags, vec!["met_varek"]);
        assert_eq!(items, vec!["torch", "sword"]);
    }
}
