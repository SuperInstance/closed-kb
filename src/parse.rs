//! Parser for a closed fact-and-rule subset.

/// A term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Atom(String),
    Int(i64),
    Var(String),
    Compound { pred: String, args: Vec<Term> },
}

/// One body goal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Call(Term),
}

/// A fact or a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub head: Term,
    pub body: Vec<Goal>,
}

/// A set of clauses in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub clauses: Vec<Clause>,
}

/// Parse facts and rules. Each clause ends with `.`.
pub fn parse_program(source: &str) -> Result<Program, String> {
    let mut parser = Parser::new(source);
    let mut clauses = Vec::new();
    parser.skip();
    while !parser.eof() {
        clauses.push(parser.clause()?);
        parser.skip();
    }
    Ok(Program { clauses })
}

/// Parse a query: one or more goals separated by commas. A trailing `.` is optional.
pub fn parse_query(source: &str) -> Result<Vec<Goal>, String> {
    let mut parser = Parser::new(source);
    parser.skip();
    let goals = parser.goals()?;
    parser.skip();
    if parser.peek() == Some('.') {
        parser.bump();
        parser.skip();
    }
    if !parser.eof() {
        return Err("trailing query text".into());
    }
    if goals.is_empty() {
        return Err("empty query".into());
    }
    Ok(goals)
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Parser { src, pos: 0 }
    }

    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip(&mut self) {
        loop {
            match self.peek() {
                Some(ch) if ch.is_whitespace() => {
                    self.bump();
                }
                Some('%') => {
                    while let Some(ch) = self.peek() {
                        self.bump();
                        if ch == '\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn clause(&mut self) -> Result<Clause, String> {
        let head = self.callable()?;
        self.skip();
        let mut body = Vec::new();
        if self.src[self.pos..].starts_with(":-") {
            self.pos += 2;
            self.skip();
            body = self.goals()?;
            self.skip();
        }
        if self.peek() != Some('.') {
            return Err("clause must end with '.'".into());
        }
        self.bump();
        Ok(Clause { head, body })
    }

    fn goals(&mut self) -> Result<Vec<Goal>, String> {
        let mut goals = vec![Goal::Call(self.callable()?)];
        loop {
            self.skip();
            if self.peek() == Some(',') {
                self.bump();
                self.skip();
                goals.push(Goal::Call(self.callable()?));
            } else {
                break;
            }
        }
        Ok(goals)
    }

    fn callable(&mut self) -> Result<Term, String> {
        let name = self.name()?;
        self.skip();
        if self.peek() == Some('(') {
            self.bump();
            self.skip();
            let mut args = Vec::new();
            if self.peek() != Some(')') {
                loop {
                    args.push(self.term()?);
                    self.skip();
                    if self.peek() == Some(',') {
                        self.bump();
                        self.skip();
                    } else {
                        break;
                    }
                }
            }
            if self.peek() != Some(')') {
                return Err("expected ')'".into());
            }
            self.bump();
            Ok(Term::Compound { pred: name, args })
        } else {
            Ok(Term::Atom(name))
        }
    }

    fn term(&mut self) -> Result<Term, String> {
        self.skip();
        match self.peek() {
            Some('\'') => Ok(Term::Atom(self.quoted()?)),
            Some(ch) if ch == '-' || ch.is_ascii_digit() => self.integer(),
            Some(ch) if ch.is_ascii_uppercase() || ch == '_' => Ok(Term::Var(self.name()?)),
            Some(ch) if ch.is_ascii_lowercase() => self.callable(),
            _ => Err("expected a term".into()),
        }
    }

    fn integer(&mut self) -> Result<Term, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.bump();
        }
        let digits = self.pos;
        while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            self.bump();
        }
        if self.pos == digits {
            return Err("expected integer".into());
        }
        let text = &self.src[start..self.pos];
        let value = text
            .parse::<i64>()
            .map_err(|_| "integer out of range".to_string())?;
        Ok(Term::Int(value))
    }

    fn name(&mut self) -> Result<String, String> {
        let start = self.pos;
        match self.peek() {
            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => {
                self.bump();
            }
            _ => return Err("expected a name".into()),
        }
        while matches!(self.peek(), Some(ch) if ch.is_ascii_alphanumeric() || ch == '_') {
            self.bump();
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn quoted(&mut self) -> Result<String, String> {
        self.bump();
        let mut out = String::new();
        loop {
            match self.bump() {
                Some('\'') => {
                    if self.peek() == Some('\'') {
                        self.bump();
                        out.push('\'');
                    } else {
                        return Ok(out);
                    }
                }
                Some(ch) => out.push(ch),
                None => return Err("unterminated quoted atom".into()),
            }
        }
    }
}
