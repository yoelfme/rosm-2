//! The Python text reader (#323): it reads a Python launch file as text and
//! never runs, imports or sources it. It parses the subset that launch files
//! use (imports, assignments, calls, lists, dicts, strings, `+`, `with open`)
//! and gives the launch description as values. A construct that only Python
//! can give a value to becomes a refusal that names it.
use super::{Call, Value, needs_python};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    /// An f-string: its value needs Python.
    FStr,
    Num(String),
    Op(String),
    Newline,
    Indent,
    Dedent,
    End,
}

struct Token {
    tok: Tok,
    line: usize,
}

const OPERATORS: [&str; 26] = [
    "**=", "//=", ">>=", "<<=", "...", "->", "**", "//", "==", "!=", "<=", ">=", "+=", "-=", "*=",
    "/=", "%=", "&=", "|=", "^=", ":=", "<<", ">>", "@=", "<>", "!",
];

fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens: Vec<Token> = Vec::new();
    let mut indents = vec![0usize];
    let (mut i, mut line, mut depth) = (0, 1, 0usize);
    let mut line_start = true;
    let push = |tokens: &mut Vec<Token>, tok, line| tokens.push(Token { tok, line });
    while i < chars.len() {
        if line_start && depth == 0 {
            let mut width = 0;
            while i < chars.len() && matches!(chars[i], ' ' | '\t' | '\x0c') {
                width += if chars[i] == '\t' { 8 - width % 8 } else { 1 };
                i += 1;
            }
            match chars.get(i) {
                None => break,
                Some('#' | '\n' | '\r') => {}
                Some('\\') if chars.get(i + 1) == Some(&'\n') => {}
                Some(_) => {
                    line_start = false;
                    if width > *indents.last().unwrap_or(&0) {
                        indents.push(width);
                        push(&mut tokens, Tok::Indent, line);
                    }
                    while width < *indents.last().unwrap_or(&0) {
                        indents.pop();
                        push(&mut tokens, Tok::Dedent, line);
                    }
                    if width != *indents.last().unwrap_or(&0) {
                        return Err(format!("line {line}: the indentation does not match"));
                    }
                }
            }
            if i >= chars.len() {
                break;
            }
        }
        let c = chars[i];
        match c {
            ' ' | '\t' | '\x0c' | '\r' => i += 1,
            '#' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '\\' if chars.get(i + 1) == Some(&'\n') => {
                i += 2;
                line += 1;
            }
            '\\' if chars.get(i + 1) == Some(&'\r') && chars.get(i + 2) == Some(&'\n') => {
                i += 3;
                line += 1;
            }
            '\n' => {
                i += 1;
                if depth == 0 {
                    if tokens
                        .last()
                        .is_some_and(|t| !matches!(t.tok, Tok::Newline))
                    {
                        push(&mut tokens, Tok::Newline, line);
                    }
                    line_start = true;
                }
                line += 1;
            }
            '\'' | '"' => {
                let (tok, next, lines) = string(&chars, i, "", line)?;
                push(&mut tokens, tok, line);
                i = next;
                line += lines;
            }
            c if c.is_ascii_digit()
                || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) =>
            {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric()
                        || chars[i] == '_'
                        || chars[i] == '.'
                        || (matches!(chars[i], '+' | '-') && matches!(chars[i - 1], 'e' | 'E')))
                {
                    i += 1;
                }
                push(
                    &mut tokens,
                    Tok::Num(chars[start..i].iter().collect()),
                    line,
                );
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let prefix = word.len() <= 2 && word.chars().all(|c| "rRbBfFuU".contains(c));
                if prefix && matches!(chars.get(i), Some('\'' | '"')) {
                    let (tok, next, lines) = string(&chars, i, &word, line)?;
                    push(&mut tokens, tok, line);
                    i = next;
                    line += lines;
                } else {
                    push(&mut tokens, Tok::Name(word), line);
                }
            }
            _ => {
                let rest: String = chars[i..chars.len().min(i + 3)].iter().collect();
                let op = OPERATORS
                    .iter()
                    .find(|op| rest.starts_with(**op))
                    .map(|op| op.to_string())
                    .or_else(|| "()[]{},:.;@=+-*/%<>&|^~".contains(c).then(|| c.to_string()))
                    .ok_or_else(|| format!("line {line}: the character {c:?} is not Python"))?;
                match op.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        depth = depth
                            .checked_sub(1)
                            .ok_or_else(|| format!("line {line}: {op} closes nothing"))?
                    }
                    _ => {}
                }
                i += op.chars().count();
                push(&mut tokens, Tok::Op(op), line);
            }
        }
    }
    if depth != 0 {
        return Err(format!("line {line}: a bracket is not closed"));
    }
    if tokens
        .last()
        .is_some_and(|t| !matches!(t.tok, Tok::Newline))
    {
        push(&mut tokens, Tok::Newline, line);
    }
    for _ in 1..indents.len() {
        push(&mut tokens, Tok::Dedent, line);
    }
    push(&mut tokens, Tok::End, line);
    Ok(tokens)
}

/// A string literal from its opening quote: the token, the index after it
/// and the newlines it holds.
fn string(
    chars: &[char],
    start: usize,
    prefix: &str,
    line: usize,
) -> Result<(Tok, usize, usize), String> {
    let quote = chars[start];
    let triple = chars.get(start + 1) == Some(&quote) && chars.get(start + 2) == Some(&quote);
    let raw = prefix.contains(['r', 'R']);
    let mut i = start + if triple { 3 } else { 1 };
    let (mut text, mut lines) = (String::new(), 0);
    loop {
        let Some(&c) = chars.get(i) else {
            return Err(format!("line {line}: a string is not closed"));
        };
        if c == quote
            && (!triple || (chars.get(i + 1) == Some(&quote) && chars.get(i + 2) == Some(&quote)))
        {
            i += if triple { 3 } else { 1 };
            break;
        }
        if c == '\n' {
            if !triple {
                return Err(format!("line {line}: a string is not closed"));
            }
            lines += 1;
        }
        if c == '\\' {
            let Some(&next) = chars.get(i + 1) else {
                return Err(format!("line {line}: a string is not closed"));
            };
            i += 2;
            if next == '\n' {
                lines += 1;
                if raw {
                    text.extend(['\\', '\n']);
                }
                continue;
            }
            if raw {
                text.extend(['\\', next]);
                continue;
            }
            match next {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                '0' => text.push('\0'),
                '\\' | '\'' | '"' => text.push(next),
                other => text.extend(['\\', other]),
            }
            continue;
        }
        text.push(c);
        i += 1;
    }
    let tok = if prefix.contains(['f', 'F']) && text.contains('{') {
        Tok::FStr
    } else {
        Tok::Str(text)
    };
    Ok((tok, i, lines))
}

#[derive(Clone, Debug)]
enum Expr {
    Name(String, usize),
    Str(String),
    Num(String, usize),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Call {
        func: Box<Expr>,
        args: Vec<Expr>,
        kwargs: Vec<(String, Expr)>,
        line: usize,
    },
    Attr(Box<Expr>, String, usize),
    Index(Box<Expr>, Box<Expr>, usize),
    Add(Box<Expr>, Box<Expr>, usize),
    Neg(Box<Expr>, usize),
    /// A construct that only Python can give a value to, named.
    Other(String, usize),
}

enum Stmt {
    /// `(alias, dotted name)` pairs.
    Import(Vec<(String, String)>),
    Def(String, Vec<Stmt>),
    Assign(Expr, Expr, usize),
    Expr(Expr, usize),
    Return(Option<Expr>),
    With(Vec<(Expr, Option<String>)>, Vec<Stmt>, usize),
    Pass,
    Other(String, usize),
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

type Parsed<T> = Result<T, String>;

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.at.min(self.tokens.len() - 1)].tok
    }
    fn line(&self) -> usize {
        self.tokens[self.at.min(self.tokens.len() - 1)].line
    }
    fn next(&mut self) -> Tok {
        let tok = self.peek().clone();
        if self.at < self.tokens.len() - 1 {
            self.at += 1;
        }
        tok
    }
    fn is_op(&self, op: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if o == op)
    }
    fn is_name(&self, name: &str) -> bool {
        matches!(self.peek(), Tok::Name(n) if n == name)
    }
    fn eat_op(&mut self, op: &str) -> bool {
        let found = self.is_op(op);
        if found {
            self.next();
        }
        found
    }
    fn eat_name(&mut self, name: &str) -> bool {
        let found = self.is_name(name);
        if found {
            self.next();
        }
        found
    }
    fn expect_op(&mut self, op: &str) -> Parsed<()> {
        if self.eat_op(op) {
            Ok(())
        } else {
            Err(format!("line {}: {op} is expected", self.line()))
        }
    }
    fn name(&mut self) -> Parsed<String> {
        match self.next() {
            Tok::Name(name) => Ok(name),
            _ => Err(format!("line {}: a name is expected", self.line())),
        }
    }
    fn dotted(&mut self) -> Parsed<String> {
        let mut name = self.name()?;
        while self.eat_op(".") {
            name = format!("{name}.{}", self.name()?);
        }
        Ok(name)
    }

    /// Skip to the end of the logical line, over brackets.
    fn skip_line(&mut self) {
        while !matches!(self.peek(), Tok::Newline | Tok::End) {
            self.next();
        }
        self.next();
    }

    /// Skip tokens up to the closing bracket at this depth, which it eats.
    fn skip_to_close(&mut self) {
        let mut depth = 1;
        loop {
            match self.next() {
                Tok::Op(o) if ["(", "[", "{"].contains(&o.as_str()) => depth += 1,
                Tok::Op(o) if [")", "]", "}"].contains(&o.as_str()) => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                Tok::End => return,
                _ => {}
            }
        }
    }

    fn module(&mut self) -> Parsed<Vec<Stmt>> {
        let mut body = Vec::new();
        while !matches!(self.peek(), Tok::End) {
            if matches!(self.peek(), Tok::Newline) {
                self.next();
                continue;
            }
            body.extend(self.statement()?);
        }
        Ok(body)
    }

    fn block(&mut self) -> Parsed<Vec<Stmt>> {
        self.expect_op(":")?;
        if !matches!(self.peek(), Tok::Newline) {
            return self.simple();
        }
        self.next();
        if !matches!(self.next(), Tok::Indent) {
            return Err(format!(
                "line {}: an indented block is expected",
                self.line()
            ));
        }
        let mut body = Vec::new();
        loop {
            match self.peek() {
                Tok::Dedent => {
                    self.next();
                    return Ok(body);
                }
                Tok::End => return Ok(body),
                Tok::Newline => {
                    self.next();
                }
                _ => body.extend(self.statement()?),
            }
        }
    }

    /// Skip a compound statement's header and block, with its clauses.
    fn skip_compound(&mut self, clauses: &[&str]) -> Parsed<()> {
        loop {
            while !self.is_op(":") {
                if matches!(self.peek(), Tok::End | Tok::Newline) {
                    return Err(format!("line {}: : is expected", self.line()));
                }
                if self.eat_op("(") || self.eat_op("[") || self.eat_op("{") {
                    self.skip_to_close();
                } else {
                    self.next();
                }
            }
            self.block()?;
            if !clauses.iter().any(|clause| self.is_name(clause)) {
                return Ok(());
            }
        }
    }

    fn statement(&mut self) -> Parsed<Vec<Stmt>> {
        let line = self.line();
        let keyword = match self.peek() {
            Tok::Name(name) => name.clone(),
            Tok::Op(op) if op == "@" => {
                self.skip_line();
                return Ok(vec![Stmt::Other("a decorator".into(), line)]);
            }
            _ => String::new(),
        };
        let compound = |what: &str| vec![Stmt::Other(format!("a Python {what} statement"), line)];
        match keyword.as_str() {
            "def" => {
                self.next();
                let name = self.name()?;
                self.expect_op("(")?;
                self.skip_to_close();
                if self.eat_op("->") {
                    while !self.is_op(":") && !matches!(self.peek(), Tok::End) {
                        self.next();
                    }
                }
                Ok(vec![Stmt::Def(name, self.block()?)])
            }
            "with" => {
                self.next();
                let mut items = Vec::new();
                loop {
                    let expr = self.test()?;
                    let alias = if self.eat_name("as") {
                        Some(self.name()?)
                    } else {
                        None
                    };
                    items.push((expr, alias));
                    if !self.eat_op(",") {
                        break;
                    }
                }
                Ok(vec![Stmt::With(items, self.block()?, line)])
            }
            "if" | "for" | "while" | "try" | "class" | "async" => {
                self.next();
                let clauses: &[&str] = match keyword.as_str() {
                    "if" => &["elif", "else"],
                    "for" | "while" => &["else"],
                    "try" => &["except", "else", "finally"],
                    _ => &[],
                };
                self.skip_compound(clauses)?;
                Ok(compound(&keyword))
            }
            _ => self.simple(),
        }
    }

    /// Simple statements up to the end of the line.
    fn simple(&mut self) -> Parsed<Vec<Stmt>> {
        let mut body = Vec::new();
        loop {
            body.push(self.small()?);
            if !self.eat_op(";") || matches!(self.peek(), Tok::Newline | Tok::End) {
                break;
            }
        }
        match self.next() {
            Tok::Newline | Tok::End => Ok(body),
            _ => Err(format!("line {}: the statement does not end", self.line())),
        }
    }

    fn small(&mut self) -> Parsed<Stmt> {
        let line = self.line();
        let keyword = match self.peek() {
            Tok::Name(name) => name.clone(),
            _ => String::new(),
        };
        match keyword.as_str() {
            "import" => {
                self.next();
                let mut names = Vec::new();
                loop {
                    let name = self.dotted()?;
                    // `import os.path` binds `os`; `import a.b as c` binds `c` to `a.b`.
                    if self.eat_name("as") {
                        names.push((self.name()?, name));
                    } else {
                        let first = name.split('.').next().unwrap_or_default().to_owned();
                        names.push((first.clone(), first));
                    }
                    if !self.eat_op(",") {
                        break;
                    }
                }
                Ok(Stmt::Import(names))
            }
            "from" => {
                self.next();
                let mut module = String::new();
                while self.is_op(".") || self.is_op("...") {
                    if let Tok::Op(dots) = self.next() {
                        module += &dots;
                    }
                }
                if !self.is_name("import") {
                    module += &self.dotted()?;
                }
                if !self.eat_name("import") {
                    return Err(format!("line {line}: import is expected"));
                }
                let parenthesized = self.eat_op("(");
                let mut names = Vec::new();
                if self.eat_op("*") {
                    return Ok(Stmt::Other("import *".into(), line));
                }
                loop {
                    if parenthesized && self.is_op(")") {
                        break;
                    }
                    let name = self.name()?;
                    let alias = if self.eat_name("as") {
                        self.name()?
                    } else {
                        name.clone()
                    };
                    names.push((alias, format!("{module}.{name}")));
                    if !self.eat_op(",") {
                        break;
                    }
                }
                if parenthesized {
                    self.expect_op(")")?;
                }
                Ok(Stmt::Import(names))
            }
            "return" => {
                self.next();
                if matches!(self.peek(), Tok::Newline | Tok::End) || self.is_op(";") {
                    Ok(Stmt::Return(None))
                } else {
                    Ok(Stmt::Return(Some(self.tuple()?)))
                }
            }
            "pass" => {
                self.next();
                Ok(Stmt::Pass)
            }
            "break" | "continue" | "raise" | "del" | "global" | "nonlocal" | "assert" | "yield" => {
                while !matches!(self.peek(), Tok::Newline | Tok::End) && !self.is_op(";") {
                    if self.eat_op("(") || self.eat_op("[") || self.eat_op("{") {
                        self.skip_to_close();
                    } else {
                        self.next();
                    }
                }
                Ok(Stmt::Other(format!("a Python {keyword} statement"), line))
            }
            _ => {
                let target = self.tuple()?;
                if self.eat_op(":") {
                    self.test()?;
                    if !self.eat_op("=") {
                        return Ok(Stmt::Pass);
                    }
                    return Ok(Stmt::Assign(target, self.tuple()?, line));
                }
                if self.eat_op("=") {
                    let value = self.tuple()?;
                    if self.is_op("=") {
                        while !matches!(self.peek(), Tok::Newline | Tok::End) {
                            self.next();
                        }
                        return Ok(Stmt::Other("a chained assignment".into(), line));
                    }
                    return Ok(Stmt::Assign(target, value, line));
                }
                if let Tok::Op(op) = self.peek()
                    && op.len() >= 2
                    && op.ends_with('=')
                    && !["==", "!=", "<=", ">="].contains(&op.as_str())
                {
                    while !matches!(self.peek(), Tok::Newline | Tok::End) {
                        self.next();
                    }
                    return Ok(Stmt::Other("an augmented assignment".into(), line));
                }
                Ok(Stmt::Expr(target, line))
            }
        }
    }

    /// An expression list: more than one item is a tuple.
    fn tuple(&mut self) -> Parsed<Expr> {
        let first = self.test()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.eat_op(",") {
            if matches!(self.peek(), Tok::Newline | Tok::End) || self.is_op("=") || self.is_op(")")
            {
                break;
            }
            items.push(self.test()?);
        }
        Ok(Expr::List(items))
    }

    fn test(&mut self) -> Parsed<Expr> {
        let line = self.line();
        if self.eat_name("lambda") {
            while !self.is_op(":") && !matches!(self.peek(), Tok::End) {
                self.next();
            }
            self.expect_op(":")?;
            self.test()?;
            return Ok(Expr::Other("a lambda".into(), line));
        }
        let expr = self.or()?;
        if self.eat_name("if") {
            self.or()?;
            if !self.eat_name("else") {
                return Err(format!("line {line}: else is expected"));
            }
            self.test()?;
            return Ok(Expr::Other("a conditional expression".into(), line));
        }
        if self.eat_op(":=") {
            self.test()?;
            return Ok(Expr::Other("an assignment expression".into(), line));
        }
        Ok(expr)
    }

    fn or(&mut self) -> Parsed<Expr> {
        let line = self.line();
        let mut expr = self.not()?;
        while self.eat_name("or") || self.eat_name("and") {
            self.not()?;
            expr = Expr::Other("a Python and/or".into(), line);
        }
        Ok(expr)
    }

    fn not(&mut self) -> Parsed<Expr> {
        let line = self.line();
        if self.eat_name("not") {
            self.not()?;
            return Ok(Expr::Other("a Python not".into(), line));
        }
        let mut expr = self.arith()?;
        loop {
            let comparison = ["==", "!=", "<", ">", "<=", ">=", "<>"]
                .iter()
                .any(|op| self.is_op(op))
                || self.is_name("in")
                || self.is_name("is")
                || (self.is_name("not")
                    && matches!(self.tokens.get(self.at + 1).map(|t| &t.tok), Some(Tok::Name(n)) if n == "in"));
            if !comparison {
                return Ok(expr);
            }
            self.next();
            self.eat_name("not");
            self.eat_name("in");
            self.arith()?;
            expr = Expr::Other("a Python comparison".into(), line);
        }
    }

    fn arith(&mut self) -> Parsed<Expr> {
        let mut expr = self.term()?;
        loop {
            let line = self.line();
            if self.eat_op("+") {
                expr = Expr::Add(Box::new(expr), Box::new(self.term()?), line);
            } else if self.eat_op("-") {
                self.term()?;
                expr = Expr::Other("a Python subtraction".into(), line);
            } else {
                return Ok(expr);
            }
        }
    }

    fn term(&mut self) -> Parsed<Expr> {
        let mut expr = self.factor()?;
        loop {
            let line = self.line();
            let op = ["*", "/", "//", "%", "@", "|", "&", "^", "<<", ">>"]
                .into_iter()
                .find(|op| self.is_op(op));
            let Some(op) = op else {
                return Ok(expr);
            };
            self.next();
            self.factor()?;
            expr = Expr::Other(format!("the Python operator {op}"), line);
        }
    }

    fn factor(&mut self) -> Parsed<Expr> {
        let line = self.line();
        if self.eat_op("-") {
            return Ok(Expr::Neg(Box::new(self.factor()?), line));
        }
        if self.eat_op("+") {
            return self.factor();
        }
        if self.eat_op("~") {
            self.factor()?;
            return Ok(Expr::Other("the Python operator ~".into(), line));
        }
        let expr = self.trailers()?;
        if self.eat_op("**") {
            self.factor()?;
            return Ok(Expr::Other("the Python operator **".into(), line));
        }
        Ok(expr)
    }

    fn trailers(&mut self) -> Parsed<Expr> {
        let mut expr = self.atom()?;
        loop {
            let line = self.line();
            if self.eat_op("(") {
                expr = self.call(expr, line)?;
            } else if self.eat_op("[") {
                if self.is_op(":") {
                    self.skip_to_close();
                    expr = Expr::Other("a Python slice".into(), line);
                    continue;
                }
                let index = self.tuple()?;
                if !self.eat_op("]") {
                    self.skip_to_close();
                    expr = Expr::Other("a Python slice".into(), line);
                    continue;
                }
                expr = Expr::Index(Box::new(expr), Box::new(index), line);
            } else if self.eat_op(".") {
                expr = Expr::Attr(Box::new(expr), self.name()?, line);
            } else {
                return Ok(expr);
            }
        }
    }

    fn call(&mut self, func: Expr, line: usize) -> Parsed<Expr> {
        let (mut args, mut kwargs) = (Vec::new(), Vec::new());
        loop {
            if self.eat_op(")") {
                break;
            }
            if self.eat_op("*") || self.eat_op("**") {
                self.skip_to_close();
                return Ok(Expr::Other("a call with * or ** arguments".into(), line));
            }
            let keyword = matches!(self.peek(), Tok::Name(_))
                && matches!(self.tokens.get(self.at + 1).map(|t| &t.tok), Some(Tok::Op(o)) if o == "=");
            if keyword {
                let name = self.name()?;
                self.next();
                kwargs.push((name, self.test()?));
            } else {
                args.push(self.test()?);
                if self.is_name("for") || self.is_name("async") {
                    self.skip_to_close();
                    return Ok(Expr::Other("a comprehension".into(), line));
                }
            }
            if !self.eat_op(",") {
                self.expect_op(")")?;
                break;
            }
        }
        Ok(Expr::Call {
            func: Box::new(func),
            args,
            kwargs,
            line,
        })
    }

    fn atom(&mut self) -> Parsed<Expr> {
        let line = self.line();
        match self.next() {
            Tok::Name(name) if name == "await" || name == "yield" => {
                self.test()?;
                Ok(Expr::Other(format!("a Python {name}"), line))
            }
            Tok::Name(name) => Ok(Expr::Name(name, line)),
            Tok::Num(number) => Ok(Expr::Num(number, line)),
            Tok::Str(text) => {
                let mut text = text;
                let mut fstring = false;
                loop {
                    match self.peek() {
                        Tok::Str(more) => {
                            text += &more.clone();
                            self.next();
                        }
                        Tok::FStr => {
                            fstring = true;
                            self.next();
                        }
                        _ => break,
                    }
                }
                Ok(if fstring {
                    Expr::Other("an f-string".into(), line)
                } else {
                    Expr::Str(text)
                })
            }
            Tok::FStr => {
                while matches!(self.peek(), Tok::Str(_) | Tok::FStr) {
                    self.next();
                }
                Ok(Expr::Other("an f-string".into(), line))
            }
            Tok::Op(op) if op == "..." => Ok(Expr::Other("an ellipsis".into(), line)),
            Tok::Op(op) if op == "(" || op == "[" => {
                let close = if op == "(" { ")" } else { "]" };
                let mut items = Vec::new();
                let mut comma = false;
                loop {
                    if self.eat_op(close) {
                        break;
                    }
                    items.push(self.test()?);
                    if self.is_name("for") || self.is_name("async") {
                        self.skip_to_close();
                        return Ok(Expr::Other("a comprehension".into(), line));
                    }
                    if self.eat_op(",") {
                        comma = true;
                    } else {
                        self.expect_op(close)?;
                        break;
                    }
                }
                if op == "(" && items.len() == 1 && !comma {
                    return Ok(items.pop().unwrap_or(Expr::List(Vec::new())));
                }
                Ok(Expr::List(items))
            }
            Tok::Op(op) if op == "{" => {
                let mut items = Vec::new();
                loop {
                    if self.eat_op("}") {
                        break;
                    }
                    if self.eat_op("**") {
                        self.skip_to_close();
                        return Ok(Expr::Other("a dict with ** items".into(), line));
                    }
                    let key = self.test()?;
                    if !self.eat_op(":") {
                        self.skip_to_close();
                        return Ok(Expr::Other("a Python set".into(), line));
                    }
                    let value = self.test()?;
                    if self.is_name("for") || self.is_name("async") {
                        self.skip_to_close();
                        return Ok(Expr::Other("a comprehension".into(), line));
                    }
                    items.push((key, value));
                    if !self.eat_op(",") {
                        self.expect_op("}")?;
                        break;
                    }
                }
                Ok(Expr::Dict(items))
            }
            other => Err(format!(
                "line {line}: {other:?} does not start an expression"
            )),
        }
    }
}

/// The module state of one file.
struct Module<'a> {
    file: &'a Path,
    globals: HashMap<String, Value>,
    aliases: HashMap<String, String>,
    functions: Vec<String>,
    share: &'a dyn Fn(&str) -> Option<String>,
}

/// Read a Python launch file's text into the actions that
/// `generate_launch_description` returns, without running it.
pub(crate) fn read(
    file: &Path,
    text: &str,
    share: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Value>, String> {
    let display = file.display();
    let unreadable = |reason: String| format!("launch file not readable: {reason}: {display}");
    let tokens = tokenize(text).map_err(unreadable)?;
    let body = Parser { tokens, at: 0 }.module().map_err(unreadable)?;
    let mut module = Module {
        file,
        globals: HashMap::new(),
        aliases: HashMap::new(),
        functions: Vec::new(),
        share,
    };
    let mut globals = HashMap::new();
    let mut definitions = HashMap::new();
    module.run(&body, &mut globals, &mut definitions)?;
    module.globals = globals;
    let Some(entry) = definitions.remove("generate_launch_description") else {
        return Err(unreadable(
            "it defines no generate_launch_description".into(),
        ));
    };
    let mut locals = HashMap::new();
    let value = module.run(&entry, &mut locals, &mut definitions)?;
    match value {
        Some(Value::Description(actions)) => Ok(actions),
        Some(Value::Fail(sentence)) => Err(sentence),
        _ => Err(unreadable(
            "generate_launch_description does not return a LaunchDescription".into(),
        )),
    }
}

impl Module<'_> {
    fn at(&self, line: usize) -> String {
        format!("{} line {line}", self.file.display())
    }

    fn run(
        &mut self,
        body: &[Stmt],
        locals: &mut HashMap<String, Value>,
        definitions: &mut HashMap<String, Vec<Stmt>>,
    ) -> Result<Option<Value>, String> {
        for statement in body {
            match statement {
                Stmt::Import(names) => {
                    for (alias, name) in names {
                        self.aliases.insert(alias.clone(), name.clone());
                    }
                }
                Stmt::Def(name, body) => {
                    self.functions.push(name.clone());
                    definitions.insert(name.clone(), body.iter().map(clone_stmt).collect());
                }
                Stmt::Assign(Expr::Name(name, _), value, _) => {
                    let value = self.eval(value, locals);
                    locals.insert(name.clone(), value);
                }
                Stmt::Assign(_, _, line) => {
                    return Err(needs_python(
                        &self.at(*line),
                        "an assignment to more than one name or to a part of a value",
                    ));
                }
                Stmt::Expr(Expr::Str(_), _) | Stmt::Pass => {}
                Stmt::Expr(
                    Expr::Call {
                        func, args, line, ..
                    },
                    _,
                ) if matches!(&**func, Expr::Attr(target, method, _)
                        if matches!(&**target, Expr::Name(..)) && (method == "add_action" || method == "add_entity")) =>
                {
                    let Expr::Attr(target, _, _) = &**func else {
                        continue;
                    };
                    let Expr::Name(name, _) = &**target else {
                        continue;
                    };
                    let action = match args.as_slice() {
                        [action] => self.eval(action, locals),
                        _ => {
                            return Err(needs_python(
                                &self.at(*line),
                                "add_action with other than one action",
                            ));
                        }
                    };
                    match locals.get_mut(name) {
                        Some(Value::Description(actions)) => actions.push(action),
                        _ => {
                            return Err(needs_python(
                                &self.at(*line),
                                &format!(
                                    "{name}.add_action on a value that is not a LaunchDescription"
                                ),
                            ));
                        }
                    }
                }
                Stmt::Expr(_, line) => {
                    return Err(needs_python(
                        &self.at(*line),
                        "a Python expression statement",
                    ));
                }
                Stmt::Return(value) => {
                    return Ok(Some(match value {
                        Some(value) => self.eval(value, locals),
                        None => Value::None,
                    }));
                }
                Stmt::With(items, body, line) => {
                    for (expr, alias) in items {
                        let opened = match expr {
                            Expr::Call { func, args, .. }
                                if matches!(&**func, Expr::Name(n, _) if n == "open")
                                    && !args.is_empty() =>
                            {
                                match self.eval(&args[0], locals) {
                                    Value::Str(path) | Value::Path(path) => Value::Handle(path),
                                    Value::Fail(sentence) => return Err(sentence),
                                    _ => {
                                        return Err(needs_python(
                                            &self.at(*line),
                                            "open() of a path that is not text",
                                        ));
                                    }
                                }
                            }
                            _ => {
                                return Err(needs_python(
                                    &self.at(*line),
                                    "a with statement other than with open()",
                                ));
                            }
                        };
                        if let Some(alias) = alias {
                            locals.insert(alias.clone(), opened);
                        }
                    }
                    if let Some(value) = self.run(body, locals, definitions)? {
                        return Ok(Some(value));
                    }
                }
                Stmt::Other(what, line) => return Err(needs_python(&self.at(*line), what)),
            }
        }
        Ok(None)
    }

    fn lookup(&self, name: &str, locals: &HashMap<String, Value>, line: usize) -> Value {
        match name {
            "True" => return Value::Bool(true),
            "False" => return Value::Bool(false),
            "None" => return Value::None,
            _ => {}
        }
        if let Some(value) = locals.get(name).or_else(|| self.globals.get(name)) {
            return value.clone();
        }
        let full = self
            .aliases
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_owned());
        Value::Global(full, self.at(line))
    }

    fn eval(&self, expr: &Expr, locals: &HashMap<String, Value>) -> Value {
        match expr {
            Expr::Name(name, line) => self.lookup(name, locals, *line),
            Expr::Str(text) => Value::Str(text.clone()),
            Expr::Num(number, line) => {
                let digits = number.replace('_', "");
                if let Ok(int) = digits.parse::<i64>() {
                    Value::Int(int)
                } else if let Ok(float) = digits.parse::<f64>() {
                    Value::Float(float)
                } else {
                    Value::Fail(needs_python(
                        &self.at(*line),
                        &format!("the number {number}"),
                    ))
                }
            }
            Expr::List(items) => Value::List(items.iter().map(|i| self.eval(i, locals)).collect()),
            Expr::Dict(items) => Value::Dict(
                items
                    .iter()
                    .map(|(k, v)| (self.eval(k, locals), self.eval(v, locals)))
                    .collect(),
            ),
            Expr::Attr(target, name, line) => match self.eval(target, locals) {
                Value::Global(global, _) => {
                    Value::Global(format!("{global}.{name}"), self.at(*line))
                }
                Value::Path(path) if name == "parent" => Value::Path(
                    Path::new(&path)
                        .parent()
                        .map_or(path.clone(), |p| p.display().to_string()),
                ),
                Value::Path(path) if name == "name" => Value::Str(
                    Path::new(&path)
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                ),
                fail @ Value::Fail(_) => fail,
                _ => Value::Fail(needs_python(
                    &self.at(*line),
                    &format!("the Python attribute {name}"),
                )),
            },
            Expr::Index(target, index, line) => {
                let (target, index) = (self.eval(target, locals), self.eval(index, locals));
                match (&target, &index) {
                    (Value::Fail(_), _) => target,
                    (_, Value::Fail(_)) => index,
                    (Value::Dict(items), _) => items
                        .iter()
                        .find(|(key, _)| same_key(key, &index))
                        .map(|(_, value)| value.clone())
                        .unwrap_or_else(|| {
                            Value::Fail(needs_python(
                                &self.at(*line),
                                "a dict lookup of a key it does not hold",
                            ))
                        }),
                    (Value::List(items), Value::Int(i)) => {
                        let at = if *i < 0 { items.len() as i64 + i } else { *i };
                        usize::try_from(at)
                            .ok()
                            .and_then(|at| items.get(at).cloned())
                            .unwrap_or_else(|| {
                                Value::Fail(needs_python(
                                    &self.at(*line),
                                    "a list index out of range",
                                ))
                            })
                    }
                    (Value::Global(global, _), _) => {
                        Value::Fail(needs_python(&self.at(*line), &format!("{global}[...]")))
                    }
                    _ => Value::Fail(needs_python(&self.at(*line), "a Python subscript")),
                }
            }
            Expr::Add(left, right, line) => {
                match (self.eval(left, locals), self.eval(right, locals)) {
                    (fail @ Value::Fail(_), _) | (_, fail @ Value::Fail(_)) => fail,
                    (Value::Str(a), Value::Str(b)) => Value::Str(a + &b),
                    (Value::List(mut a), Value::List(b)) => {
                        a.extend(b);
                        Value::List(a)
                    }
                    (Value::Int(a), Value::Int(b)) => a.checked_add(b).map_or_else(
                        || Value::Fail(needs_python(&self.at(*line), "a Python addition")),
                        Value::Int,
                    ),
                    (Value::Float(a), Value::Float(b)) => Value::Float(a + b),
                    _ => Value::Fail(needs_python(&self.at(*line), "a Python addition")),
                }
            }
            Expr::Neg(value, line) => match self.eval(value, locals) {
                Value::Int(i) => i.checked_neg().map_or_else(
                    || Value::Fail(needs_python(&self.at(*line), "a Python negation")),
                    Value::Int,
                ),
                Value::Float(f) => Value::Float(-f),
                fail @ Value::Fail(_) => fail,
                _ => Value::Fail(needs_python(&self.at(*line), "a Python negation")),
            },
            Expr::Other(what, line) => Value::Fail(needs_python(&self.at(*line), what)),
            Expr::Call {
                func,
                args,
                kwargs,
                line,
            } => {
                let args: Vec<Value> = args.iter().map(|a| self.eval(a, locals)).collect();
                let kwargs: Vec<(String, Value)> = kwargs
                    .iter()
                    .map(|(k, v)| (k.clone(), self.eval(v, locals)))
                    .collect();
                if let Expr::Attr(target, method, _) = &**func {
                    let target = self.eval(target, locals);
                    return self.method(target, method, args, kwargs, *line);
                }
                match self.eval(func, locals) {
                    Value::Global(name, _) => self.function(&name, args, kwargs, *line),
                    fail @ Value::Fail(_) => fail,
                    _ => Value::Fail(needs_python(
                        &self.at(*line),
                        "a call of a value that is not a function",
                    )),
                }
            }
        }
    }

    fn method(
        &self,
        target: Value,
        method: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
        line: usize,
    ) -> Value {
        match (target, method) {
            (Value::Global(global, _), _) => {
                self.function(&format!("{global}.{method}"), args, kwargs, line)
            }
            (fail @ Value::Fail(_), _) => fail,
            (Value::Dict(items), "items") if args.is_empty() => Value::List(
                items
                    .into_iter()
                    .map(|(k, v)| Value::List(vec![k, v]))
                    .collect(),
            ),
            (Value::Str(separator), "join") if args.len() == 1 => match &args[0] {
                Value::List(items) => {
                    let mut joined = Vec::new();
                    for (index, item) in items.iter().enumerate() {
                        if index > 0 {
                            joined.push(Value::Str(separator.clone()));
                        }
                        joined.push(item.clone());
                    }
                    flatten_text(joined)
                }
                fail @ Value::Fail(_) => fail.clone(),
                _ => Value::Fail(needs_python(
                    &self.at(line),
                    "str.join of a value that is not a list",
                )),
            },
            (Value::Handle(path), "read") if args.is_empty() => Value::FileText(path.into()),
            (Value::Path(path), "resolve" | "absolute") => Value::Path(path),
            _ => Value::Fail(needs_python(
                &self.at(line),
                &format!("the Python method {method}"),
            )),
        }
    }

    fn function(
        &self,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
        line: usize,
    ) -> Value {
        let at = self.at(line);
        if self.functions.iter().any(|f| f == name) {
            return Value::Fail(needs_python(&at, &format!("the Python function {name}")));
        }
        let last = name.rsplit('.').next().unwrap_or(name);
        let first = |args: &[Value]| args.first().cloned().unwrap_or(Value::None);
        match name {
            "os.path.join" => path_join(args),
            "get_package_share_directory"
            | "ament_index_python.packages.get_package_share_directory"
            | "ament_index_python.get_package_share_directory" => match first(&args) {
                Value::Str(package) => match (self.share)(&package) {
                    Some(path) => Value::Str(path),
                    None => Value::Fail(format!(
                        "{at}: package {package} not found in AMENT_PREFIX_PATH"
                    )),
                },
                fail @ Value::Fail(_) => fail,
                _ => Value::Fail(needs_python(
                    &at,
                    "get_package_share_directory of a value that is not text",
                )),
            },
            "str" => match first(&args) {
                Value::Path(path) => Value::Str(path),
                value => value,
            },
            "Path" | "pathlib.Path" => match path_join(args) {
                Value::Str(path) => Value::Path(path),
                other => other,
            },
            _ if last == "LaunchDescription" => {
                let mut actions = Vec::new();
                match args.into_iter().next() {
                    Some(Value::List(items)) => actions = items,
                    Some(fail @ Value::Fail(_)) => return fail,
                    Some(Value::None) | None => {}
                    Some(_) => {
                        return Value::Fail(needs_python(
                            &at,
                            "a LaunchDescription of a value that is not a list",
                        ));
                    }
                }
                Value::Description(actions)
            }
            _ if name.starts_with("os.")
                || name.starts_with("sys.")
                || name.starts_with("subprocess.")
                || name.starts_with("yaml.")
                || name.starts_with("xacro.")
                || name.starts_with("json.")
                || name.starts_with("shutil.")
                || name.starts_with("tempfile.") =>
            {
                Value::Fail(needs_python(&at, &format!("the Python call {name}()")))
            }
            _ => Value::Call(Call {
                name: last.to_owned(),
                args,
                kwargs,
                at,
            }),
        }
    }
}

fn same_key(key: &Value, index: &Value) -> bool {
    match (key, index) {
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        _ => false,
    }
}

/// `os.path.join`: a later absolute part starts the path again. Parts that
/// are substitutions keep their order with `/` between them.
fn path_join(args: Vec<Value>) -> Value {
    if let Some(fail) = args.iter().find(|a| matches!(a, Value::Fail(_))) {
        return fail.clone();
    }
    if args
        .iter()
        .all(|a| matches!(a, Value::Str(_) | Value::Path(_)))
    {
        let mut path = std::path::PathBuf::new();
        for arg in &args {
            if let Value::Str(part) | Value::Path(part) = arg {
                path.push(part);
            }
        }
        return Value::Str(path.display().to_string());
    }
    let mut parts = Vec::new();
    for (index, arg) in args.into_iter().enumerate() {
        if index > 0 {
            parts.push(Value::Str("/".into()));
        }
        parts.push(arg);
    }
    Value::List(parts)
}

/// Join texts into one string when every part is text.
fn flatten_text(parts: Vec<Value>) -> Value {
    if parts.iter().all(|p| matches!(p, Value::Str(_))) {
        Value::Str(
            parts
                .into_iter()
                .map(|p| match p {
                    Value::Str(s) => s,
                    _ => String::new(),
                })
                .collect(),
        )
    } else {
        Value::List(parts)
    }
}

fn clone_stmt(statement: &Stmt) -> Stmt {
    match statement {
        Stmt::Import(names) => Stmt::Import(names.clone()),
        Stmt::Def(name, body) => Stmt::Def(name.clone(), body.iter().map(clone_stmt).collect()),
        Stmt::Assign(target, value, line) => Stmt::Assign(target.clone(), value.clone(), *line),
        Stmt::Expr(expr, line) => Stmt::Expr(expr.clone(), *line),
        Stmt::Return(value) => Stmt::Return(value.clone()),
        Stmt::With(items, body, line) => {
            Stmt::With(items.clone(), body.iter().map(clone_stmt).collect(), *line)
        }
        Stmt::Pass => Stmt::Pass,
        Stmt::Other(what, line) => Stmt::Other(what.clone(), *line),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actions(text: &str) -> Result<Vec<Value>, String> {
        read(Path::new("/t.launch.py"), text, &|p| {
            Some(format!("/share/{p}"))
        })
    }

    #[test]
    fn strings_join_and_continue_over_lines() {
        let text = "def generate_launch_description():\n    a = 'x' \\\n        'y'\n    return LaunchDescription([Node(arguments=[a + 'z', \"\"\"q\nr\"\"\"])])\n";
        let actions = actions(text).unwrap();
        let [Value::Call(node)] = actions.as_slice() else {
            panic!("{actions:?}")
        };
        assert_eq!(
            format!("{:?}", node.kwargs[0].1),
            r#"List([Str("xyz"), Str("q\nr")])"#
        );
    }

    #[test]
    fn python_logic_names_the_construct_and_its_line() {
        for (text, what) in [
            (
                "def generate_launch_description():\n    if x:\n        pass\n    return LaunchDescription([])\n",
                "a Python if statement",
            ),
            (
                "import os\ndef generate_launch_description():\n    m = os.environ['M']\n    return LaunchDescription([Node(name=m)])\n",
                "os.environ[...]",
            ),
            (
                "def generate_launch_description():\n    return LaunchDescription([x for x in y])\n",
                "a comprehension",
            ),
            (
                "def generate_launch_description():\n    return LaunchDescription([f'{a}'])\n",
                "an f-string",
            ),
        ] {
            let error = match actions(text) {
                Err(error) => error,
                Ok(actions) => match &actions[..] {
                    [Value::Call(call)] => match &call.kwargs[0].1 {
                        Value::Fail(sentence) => sentence.clone(),
                        other => panic!("{other:?}"),
                    },
                    [Value::Fail(sentence)] => sentence.clone(),
                    other => panic!("{other:?}"),
                },
            };
            assert!(error.contains(what), "{error}");
            assert!(error.ends_with(super::super::EVALUATE), "{error}");
        }
    }

    #[test]
    fn broken_text_is_a_named_refusal() {
        for text in [
            "def generate_launch_description(:\n",
            "x = 'open\n",
            "  x = 1\n",
            "x = (1\n",
            "def f():\nreturn 1\n",
            "",
        ] {
            let error = actions(text).unwrap_err();
            assert!(error.starts_with("launch file not readable: "), "{error}");
        }
    }
}
