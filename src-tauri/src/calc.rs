//! A small, exact calculator, so models do not have to guess at arithmetic.
use crate::error::{Error, Result};

struct P<'a> {
    s: std::iter::Peekable<std::str::Chars<'a>>,
    depth: u32,
}
fn bad(m: &str) -> Error {
    Error::invalid(m)
}
impl P<'_> {
    fn ws(&mut self) -> Option<char> {
        while self.s.next_if(|c| c.is_whitespace()).is_some() {}
        self.s.peek().copied()
    }
    fn eat(&mut self, c: char) -> bool {
        self.ws() == Some(c) && self.s.next().is_some()
    }
    fn sum(&mut self) -> Result<f64> {
        self.depth += 1;
        if self.depth > 60 {
            return Err(bad("That calculation is nested too deeply."));
        }
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.product()?;
            } else if self.eat('-') {
                v -= self.product()?;
            } else {
                self.depth -= 1;
                return Ok(v);
            }
        }
    }
    fn product(&mut self) -> Result<f64> {
        let mut v = self.sign()?;
        loop {
            match self.ws() {
                Some('*' | '×') => {
                    self.s.next();
                    v *= self.sign()?;
                }
                Some('/' | '÷') => {
                    self.s.next();
                    v /= self.sign()?;
                }
                Some('m') if self.s.clone().take(3).collect::<String>() == "mod" => {
                    self.s.by_ref().take(3).for_each(drop);
                    v = v.rem_euclid(self.sign()?);
                }
                _ => return Ok(v),
            }
        }
    }
    fn sign(&mut self) -> Result<f64> {
        let mut minus = false;
        loop {
            if self.eat('-') {
                minus = !minus;
            } else if !self.eat('+') {
                break;
            }
        }
        let v = self.power()?;
        Ok(if minus { -v } else { v })
    }
    fn power(&mut self) -> Result<f64> {
        let mut v = self.atom()?;
        while self.eat('%') {
            v /= 100.0;
        }
        if self.eat('^') {
            self.depth += 1;
            if self.depth > 60 {
                return Err(bad("That calculation is nested too deeply."));
            }
            v = v.powf(self.sign()?);
            self.depth -= 1;
        }
        Ok(v)
    }
    fn atom(&mut self) -> Result<f64> {
        match self.ws() {
            Some('(') => {
                self.s.next();
                let v = self.sum()?;
                if self.eat(')') { Ok(v) } else { Err(bad("A closing bracket is missing.")) }
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let mut t = String::new();
                while let Some(c) = self.s.next_if(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '_')) {
                    if c == '.' || c.is_ascii_digit() {
                        t.push(c);
                    }
                }
                t.parse().map_err(|_| bad("That number is not valid."))
            }
            Some(c) if c.is_alphabetic() => {
                let mut n = String::new();
                while let Some(c) = self.s.next_if(|c| c.is_alphanumeric()) {
                    n.push(c.to_ascii_lowercase());
                }
                match n.as_str() {
                    "pi" => return Ok(std::f64::consts::PI),
                    "e" => return Ok(std::f64::consts::E),
                    _ => {}
                }
                if !self.eat('(') {
                    return Err(bad("Use numbers, + - * / ^ %, brackets and functions such as sqrt(2)."));
                }
                let v = self.sum()?;
                if !self.eat(')') {
                    return Err(bad("A closing bracket is missing."));
                }
                Ok(match n.as_str() {
                    "sqrt" => v.sqrt(),
                    "abs" => v.abs(),
                    "round" => v.round(),
                    "floor" => v.floor(),
                    "ceil" => v.ceil(),
                    "ln" => v.ln(),
                    "log" => v.log10(),
                    "exp" => v.exp(),
                    "sin" => v.sin(),
                    "cos" => v.cos(),
                    "tan" => v.tan(),
                    _ => return Err(bad("That function is not known.")),
                })
            }
            _ => Err(bad("The calculation is incomplete.")),
        }
    }
}

pub fn eval(s: &str) -> Result<String> {
    if s.len() > 500 {
        return Err(bad("That calculation is too long."));
    }
    let mut p = P { s: s.chars().peekable(), depth: 0 };
    let v = p.sum()?;
    if p.ws().is_some() {
        return Err(bad("Use numbers, + - * / ^ %, brackets and functions such as sqrt(2)."));
    }
    if !v.is_finite() {
        return Err(bad("That calculation has no finite result."));
    }
    // Twelve significant digits hide the noise of binary fractions.
    let r: f64 = format!("{v:.11e}").parse().unwrap_or(v);
    Ok(format!("{r}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic() {
        for (s, r) in [("2+3*4", "14"), ("(2+3)*4", "20"), ("-2^2", "-4"), ("2^3^2", "512"), ("0.1+0.2", "0.3"), ("15% * 80", "12"), ("1,250 / 4", "312.5"), ("sqrt(144) + abs(-3)", "15"), ("17 mod 5", "2"), ("2*pi", "6.28318530718")] {
            assert_eq!(eval(s).unwrap(), r, "{s}");
        }
        for s in ["", "1/0", "2+", "(1", "foo(1)", "1 2", &"(".repeat(400), &"-".repeat(400), &"2^".repeat(200)] {
            assert!(eval(s).is_err(), "{s}");
        }
    }
}
