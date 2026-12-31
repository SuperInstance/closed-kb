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
        return Err(parser.error("trailing query text"));
    }
    if goals.is_empty() {
        return Err(parser.error("empty query"));
    }
    Ok(goals)
}

fn reserved_builtin(term: &Term) -> Option<(&str, usize)> {
    let Term::Compound { pred, args } = term else {
        return None;
    };
    let arity = args.len();
    match (pred.as_str(), arity) {
        ("lt" | "le" | "gt" | "ge" | "eq", 2) | ("add" | "sub", 3) => Some((pred.as_str(), arity)),
        _ => None,
    }
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    line: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Parser {
            src,
            pos: 0,
            line: 1,
        }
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
        if ch == '\n' {
            self.line += 1;
        }
        Some(ch)
    }

    fn error(&self, message: &str) -> String {
        format!("line {}: {message}", self.line)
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
        if let Some((pred, arity)) = reserved_builtin(&head) {
            return Err(self.error(&format!("reserved predicate {pred}/{arity}")));
        }
        self.skip();
        let mut body = Vec::new();
        if self.src[self.pos..].starts_with(":-") {
            self.bump();
            self.bump();
            self.skip();
            body = self.goals()?;
            self.skip();
        }
        if self.peek() != Some('.') {
            return Err(self.error("clause must end with '.'"));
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
                return Err(self.error("expected ')'"));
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
            _ => Err(self.error("expected a term")),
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
            return Err(self.error("expected integer"));
        }
        let text = &self.src[start..self.pos];
        let value = text
            .parse::<i64>()
            .map_err(|_| self.error("integer out of range"))?;
        Ok(Term::Int(value))
    }

    fn name(&mut self) -> Result<String, String> {
        let start = self.pos;
        match self.peek() {
            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => {
                self.bump();
            }
            _ => return Err(self.error("expected a name")),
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
                None => return Err(self.error("unterminated quoted atom")),
            }
        }
    }
}
