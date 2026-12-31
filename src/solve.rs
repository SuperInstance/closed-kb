//! Backtracking query evaluation and gap reports.

use std::collections::{BTreeMap, BTreeSet};

use crate::parse::{Clause, Goal, Program, Term};

/// Search limits.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub steps: u32,
    pub depth: u32,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            steps: 10_000,
            depth: 64,
        }
    }
}

/// Why a query failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    UnknownPredicate { pred: String, arity: usize },
    NoMatch { goal: String },
    Budget,
}

/// Query result. `Yes` carries the first binding set for query variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes { bindings: BTreeMap<String, Term> },
    No(Gap),
}

/// Result of enumerating distinct binding sets.
///
/// `Complete` means the search finished. `LimitReached` means `limit` stopped
/// collection and at least one further distinct answer exists. `No(Gap::Budget)`
/// means the search was cut off before it finished, even if some answers were
/// already found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllAnswers {
    Complete {
        bindings: Vec<BTreeMap<String, Term>>,
    },
    LimitReached {
        bindings: Vec<BTreeMap<String, Term>>,
    },
    No(Gap),
}

/// Answer `goals` against `program`.
pub fn query(program: &Program, goals: &[Goal], budget: Budget) -> Answer {
    if let Some(gap) = unknown_in_query(program, goals) {
        return Answer::No(gap);
    }
    let mut solver = Solver {
        program,
        budget,
        steps: 0,
        next_var: 1,
        budget_hit: false,
    };
    let mut subst = BTreeMap::new();
    let query_vars = vars_in_goals(goals);
    match solver.solve(goals, &mut subst, 0) {
        Solve::Yes => Answer::Yes {
            bindings: project_bindings(&query_vars, &subst),
        },
        Solve::No if solver.budget_hit => Answer::No(Gap::Budget),
        Solve::No => Answer::No(diagnose(program, goals, budget)),
    }
}

/// Collect every distinct binding set for the query variables, in search order.
///
/// `limit` is the maximum number of answers to keep. If the search finds another
/// distinct answer after that, the result is [`AllAnswers::LimitReached`].
///
/// A budget stop returns [`AllAnswers::No`] with [`Gap::Budget`]. That result is
/// not a finished empty set and not a complete list.
pub fn query_all(program: &Program, goals: &[Goal], budget: Budget, limit: usize) -> AllAnswers {
    if let Some(gap) = unknown_in_query(program, goals) {
        return AllAnswers::No(gap);
    }
    let mut solver = Solver {
        program,
        budget,
        steps: 0,
        next_var: 1,
        budget_hit: false,
    };
    let mut subst = BTreeMap::new();
    let query_vars = vars_in_goals(goals);
    let mut answers = Vec::new();
    match solver.solve_all(goals, &mut subst, 0, &query_vars, limit, &mut answers) {
        Enum::Budget => AllAnswers::No(Gap::Budget),
        Enum::Limit => AllAnswers::LimitReached { bindings: answers },
        Enum::Continue if solver.budget_hit => AllAnswers::No(Gap::Budget),
        Enum::Continue if answers.is_empty() => AllAnswers::No(diagnose(program, goals, budget)),
        Enum::Continue => AllAnswers::Complete { bindings: answers },
    }
}

fn project_bindings(
    query_vars: &[String],
    subst: &BTreeMap<String, Term>,
) -> BTreeMap<String, Term> {
    let mut bindings = BTreeMap::new();
    for name in query_vars {
        if let Some(term) = subst.get(name) {
            bindings.insert(name.clone(), resolve_term(term, subst));
        } else {
            bindings.insert(name.clone(), Term::Var(name.clone()));
        }
    }
    bindings
}

fn diagnose(program: &Program, goals: &[Goal], budget: Budget) -> Gap {
    let mut prefix = Vec::new();
    let mut subst = BTreeMap::new();
    for goal in goals {
        let mut solver = Solver {
            program,
            budget,
            steps: 0,
            next_var: 1,
            budget_hit: false,
        };
        let mut trial = BTreeMap::new();
        if solver.solve(&prefix, &mut trial, 0) == Solve::Yes {
            subst = trial;
        }
        prefix.push(goal.clone());
        let mut solver = Solver {
            program,
            budget,
            steps: 0,
            next_var: 1000,
            budget_hit: false,
        };
        let mut trial = subst.clone();
        if solver.solve(std::slice::from_ref(goal), &mut trial, 0) == Solve::No {
            if solver.budget_hit {
                return Gap::Budget;
            }
            let mut fresh = 10_000;
            return explain(program, goal, &subst, budget, &mut fresh);
        }
        subst = trial;
    }
    Gap::NoMatch {
        goal: goals
            .last()
            .map(render_goal)
            .unwrap_or_else(|| "query".into()),
    }
}

fn explain(
    program: &Program,
    goal: &Goal,
    subst: &BTreeMap<String, Term>,
    budget: Budget,
    fresh: &mut u32,
) -> Gap {
    let Goal::Call(term) = goal;
    let resolved = resolve_term(term, subst);
    if let Term::Compound { pred, args } = &resolved {
        if is_builtin(pred, args.len()) {
            return Gap::NoMatch {
                goal: render_term(&resolved),
            };
        }
    }
    let Some((pred, arity)) = head_key(&resolved) else {
        return Gap::NoMatch {
            goal: render_term(&resolved),
        };
    };
    for clause in &program.clauses {
        if head_key(&clause.head) != Some((pred.clone(), arity)) {
            continue;
        }
        let renamed = rename_clause_with(clause, fresh);
        let mut trial = subst.clone();
        if !unify(&resolved, &renamed.head, &mut trial) {
            continue;
        }
        for body_goal in &renamed.body {
            let mut body_solver = Solver {
                program,
                budget,
                steps: 0,
                next_var: *fresh,
                budget_hit: false,
            };
            let mut body_subst = trial.clone();
            if body_solver.solve(std::slice::from_ref(body_goal), &mut body_subst, 0) == Solve::No {
                if body_solver.budget_hit {
                    return Gap::Budget;
                }
                *fresh = body_solver.next_var;
                return explain(program, body_goal, &trial, budget, fresh);
            }
            *fresh = body_solver.next_var;
            trial = body_subst;
        }
    }
    Gap::NoMatch {
        goal: render_term(&resolved),
    }
}

fn rename_clause_with(clause: &Clause, fresh: &mut u32) -> Clause {
    let mut map = BTreeMap::new();
    let head = rename_term_with(&clause.head, fresh, &mut map);
    let body = clause
        .body
        .iter()
        .map(|goal| {
            let Goal::Call(term) = goal;
            Goal::Call(rename_term_with(term, fresh, &mut map))
        })
        .collect();
    Clause { head, body }
}

fn rename_term_with(term: &Term, fresh: &mut u32, map: &mut BTreeMap<String, String>) -> Term {
    match term {
        Term::Var(name) => {
            let renamed = map.entry(name.clone()).or_insert_with(|| {
                let id = *fresh;
                *fresh += 1;
                format!("_{id}")
            });
            Term::Var(renamed.clone())
        }
        Term::Compound { pred, args } => Term::Compound {
            pred: pred.clone(),
            args: args
                .iter()
                .map(|arg| rename_term_with(arg, fresh, map))
                .collect(),
        },
        other => other.clone(),
    }
}

fn unknown_in_query(program: &Program, goals: &[Goal]) -> Option<Gap> {
    let mut known = BTreeSet::new();
    for clause in &program.clauses {
        if let Some(key) = head_key(&clause.head) {
            known.insert(key);
        }
    }
    for name in ["lt", "le", "gt", "ge", "eq"] {
        known.insert((name.to_string(), 2));
    }
    for name in ["add", "sub"] {
        known.insert((name.to_string(), 3));
    }
    let mut stack: Vec<Term> = goals
        .iter()
        .map(|goal| match goal {
            Goal::Call(term) => term.clone(),
        })
        .collect();
    let mut seen_rules = BTreeSet::new();
    while let Some(term) = stack.pop() {
        let Some((pred, arity)) = head_key(&term) else {
            continue;
        };
        if !known.contains(&(pred.clone(), arity)) {
            return Some(Gap::UnknownPredicate { pred, arity });
        }
        if seen_rules.insert((pred.clone(), arity)) {
            for clause in &program.clauses {
                if head_key(&clause.head) == Some((pred.clone(), arity)) {
                    for goal in &clause.body {
                        let Goal::Call(body) = goal;
                        stack.push(body.clone());
                    }
                }
            }
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Solve {
    Yes,
    No,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Enum {
    Continue,
    Limit,
    Budget,
}

struct Solver<'a> {
    program: &'a Program,
    budget: Budget,
    steps: u32,
    next_var: u32,
    budget_hit: bool,
}

impl Solver<'_> {
    fn solve(&mut self, goals: &[Goal], subst: &mut BTreeMap<String, Term>, depth: u32) -> Solve {
        if goals.is_empty() {
            return Solve::Yes;
        }
        if depth > self.budget.depth || self.steps >= self.budget.steps {
            self.budget_hit = true;
            return Solve::No;
        }
        self.steps += 1;
        let Goal::Call(goal) = &goals[0];
        let goal = resolve_term(goal, subst);
        if let Some(result) = self.builtin(&goal, subst) {
            return if result {
                self.solve(&goals[1..], subst, depth)
            } else {
                Solve::No
            };
        }
        let Some((pred, arity)) = head_key(&goal) else {
            return Solve::No;
        };
        let clauses: Vec<Clause> = self
            .program
            .clauses
            .iter()
            .filter(|clause| head_key(&clause.head) == Some((pred.clone(), arity)))
            .cloned()
            .collect();
        for clause in clauses {
            let renamed = self.rename_clause(&clause);
            let mut trial = subst.clone();
            if unify(&goal, &renamed.head, &mut trial) {
                let mut next = renamed
                    .body
                    .iter()
                    .map(|body_goal| {
                        let Goal::Call(term) = body_goal;
                        Goal::Call(term.clone())
                    })
                    .collect::<Vec<_>>();
                next.extend_from_slice(&goals[1..]);
                if self.solve(&next, &mut trial, depth + 1) == Solve::Yes {
                    *subst = trial;
                    return Solve::Yes;
                }
                if self.budget_hit {
                    return Solve::No;
                }
            }
        }
        Solve::No
    }

    fn solve_all(
        &mut self,
        goals: &[Goal],
        subst: &mut BTreeMap<String, Term>,
        depth: u32,
        query_vars: &[String],
        limit: usize,
        answers: &mut Vec<BTreeMap<String, Term>>,
    ) -> Enum {
        if goals.is_empty() {
            let bindings = project_bindings(query_vars, subst);
            if answers.iter().any(|seen| seen == &bindings) {
                return Enum::Continue;
            }
            if answers.len() == limit {
                return Enum::Limit;
            }
            answers.push(bindings);
            return Enum::Continue;
        }
        if depth > self.budget.depth || self.steps >= self.budget.steps {
            self.budget_hit = true;
            return Enum::Budget;
        }
        self.steps += 1;
        let Goal::Call(goal) = &goals[0];
        let goal = resolve_term(goal, subst);
        if let Some(result) = self.builtin(&goal, subst) {
            return if result {
                self.solve_all(&goals[1..], subst, depth, query_vars, limit, answers)
            } else {
                Enum::Continue
            };
        }
        let Some((pred, arity)) = head_key(&goal) else {
            return Enum::Continue;
        };
        let clauses: Vec<Clause> = self
            .program
            .clauses
            .iter()
            .filter(|clause| head_key(&clause.head) == Some((pred.clone(), arity)))
            .cloned()
            .collect();
        for clause in clauses {
            let renamed = self.rename_clause(&clause);
            let mut trial = subst.clone();
            if unify(&goal, &renamed.head, &mut trial) {
                let mut next = renamed
                    .body
                    .iter()
                    .map(|body_goal| {
                        let Goal::Call(term) = body_goal;
                        Goal::Call(term.clone())
                    })
                    .collect::<Vec<_>>();
                next.extend_from_slice(&goals[1..]);
                match self.solve_all(&next, &mut trial, depth + 1, query_vars, limit, answers) {
                    Enum::Continue => {}
                    stop => return stop,
                }
                if self.budget_hit {
                    return Enum::Budget;
                }
            }
        }
        Enum::Continue
    }

    fn builtin(&self, goal: &Term, subst: &mut BTreeMap<String, Term>) -> Option<bool> {
        if let Some(result) = comparison(goal) {
            return Some(result);
        }
        arithmetic(goal, subst)
    }

    fn rename_clause(&mut self, clause: &Clause) -> Clause {
        let mut map = BTreeMap::new();
        let head = self.rename_term(&clause.head, &mut map);
        let body = clause
            .body
            .iter()
            .map(|goal| {
                let Goal::Call(term) = goal;
                Goal::Call(self.rename_term(term, &mut map))
            })
            .collect();
        Clause { head, body }
    }

    fn rename_term(&mut self, term: &Term, map: &mut BTreeMap<String, String>) -> Term {
        match term {
            Term::Var(name) => {
                let fresh = map.entry(name.clone()).or_insert_with(|| {
                    let id = self.next_var;
                    self.next_var += 1;
                    format!("_{id}")
                });
                Term::Var(fresh.clone())
            }
            Term::Compound { pred, args } => Term::Compound {
                pred: pred.clone(),
                args: args.iter().map(|arg| self.rename_term(arg, map)).collect(),
            },
            other => other.clone(),
        }
    }
}

fn is_builtin(pred: &str, arity: usize) -> bool {
    matches!(
        (pred, arity),
        ("lt" | "le" | "gt" | "ge" | "eq", 2) | ("add" | "sub", 3)
    )
}

fn comparison(goal: &Term) -> Option<bool> {
    let Term::Compound { pred, args } = goal else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    let op = pred.as_str();
    if !matches!(op, "lt" | "le" | "gt" | "ge" | "eq") {
        return None;
    }
    let (Term::Int(left), Term::Int(right)) = (&args[0], &args[1]) else {
        return Some(false);
    };
    Some(match op {
        "lt" => left < right,
        "le" => left <= right,
        "gt" => left > right,
        "ge" => left >= right,
        "eq" => left == right,
        _ => false,
    })
}

fn arithmetic(goal: &Term, subst: &mut BTreeMap<String, Term>) -> Option<bool> {
    let Term::Compound { pred, args } = goal else {
        return None;
    };
    if args.len() != 3 {
        return None;
    }
    let op = pred.as_str();
    if !matches!(op, "add" | "sub") {
        return None;
    }
    let (Term::Int(left), Term::Int(right)) = (&args[0], &args[1]) else {
        return Some(false);
    };
    let result = match op {
        "add" => left.checked_add(*right),
        "sub" => left.checked_sub(*right),
        _ => None,
    };
    let Some(result) = result else {
        return Some(false);
    };
    Some(unify(&args[2], &Term::Int(result), subst))
}

fn unify(left: &Term, right: &Term, subst: &mut BTreeMap<String, Term>) -> bool {
    let left = resolve_term(left, subst);
    let right = resolve_term(right, subst);
    match (&left, &right) {
        (Term::Var(a), Term::Var(b)) if a == b => true,
        (Term::Var(name), other) | (other, Term::Var(name)) => {
            if occurs(name, other, subst) {
                return false;
            }
            subst.insert(name.clone(), other.clone());
            true
        }
        (Term::Atom(a), Term::Atom(b)) => a == b,
        (Term::Int(a), Term::Int(b)) => a == b,
        (Term::Compound { pred: p1, args: a1 }, Term::Compound { pred: p2, args: a2 }) => {
            p1 == p2
                && a1.len() == a2.len()
                && a1.iter().zip(a2.iter()).all(|(x, y)| unify(x, y, subst))
        }
        _ => false,
    }
}

fn occurs(name: &str, term: &Term, subst: &BTreeMap<String, Term>) -> bool {
    match resolve_term(term, subst) {
        Term::Var(other) => other == name,
        Term::Compound { args, .. } => args.iter().any(|arg| occurs(name, arg, subst)),
        _ => false,
    }
}

fn resolve_term(term: &Term, subst: &BTreeMap<String, Term>) -> Term {
    match term {
        Term::Var(name) => match subst.get(name) {
            Some(bound) => resolve_term(bound, subst),
            None => Term::Var(name.clone()),
        },
        Term::Compound { pred, args } => Term::Compound {
            pred: pred.clone(),
            args: args.iter().map(|arg| resolve_term(arg, subst)).collect(),
        },
        other => other.clone(),
    }
}

fn head_key(term: &Term) -> Option<(String, usize)> {
    match term {
        Term::Atom(name) => Some((name.clone(), 0)),
        Term::Compound { pred, args } => Some((pred.clone(), args.len())),
        _ => None,
    }
}

fn vars_in_goals(goals: &[Goal]) -> Vec<String> {
    let mut names = Vec::new();
    for goal in goals {
        let Goal::Call(term) = goal;
        collect_vars(term, &mut names);
    }
    names
}

fn collect_vars(term: &Term, names: &mut Vec<String>) {
    match term {
        Term::Var(name) if !names.iter().any(|seen| seen == name) => names.push(name.clone()),
        Term::Compound { args, .. } => {
            for arg in args {
                collect_vars(arg, names);
            }
        }
        _ => {}
    }
}

fn render_goal(goal: &Goal) -> String {
    let Goal::Call(term) = goal;
    render_term(term)
}

fn render_term(term: &Term) -> String {
    match term {
        Term::Atom(name) => name.clone(),
        Term::Int(value) => value.to_string(),
        Term::Var(name) => name.clone(),
        Term::Compound { pred, args } => {
            let inner = args.iter().map(render_term).collect::<Vec<_>>().join(", ");
            format!("{pred}({inner})")
        }
    }
}
