//! Linear, non-recursive scanner for a rules block. No expression nesting.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Clause, Error, Literal, MAX_ARITY, MAX_BODY, MAX_DOMAIN, MAX_SOURCE,
    Polarity, Program, Schema, Signature, Term,
};

pub(super) const MAX_NAME: usize = 64;

struct Tokens<'a>(&'a str);

impl Tokens<'_> {
    fn trivia(&mut self) -> Result<(), Error> {
        loop {
            self.0 = self.0.trim_start_matches([' ', '\n', '\r', '\t']);
            if let Some(line) = self.0.strip_prefix("//") {
                self.0 =
                    line.split_once(['\n', '\r']).map_or("", |(_, rest)| rest);
            } else if let Some(comment) = self.0.strip_prefix("/*") {
                self.0 = comment.split_once("*/").ok_or(Error::Syntax)?.1;
            } else {
                return Ok(());
            }
        }
    }

    fn take(&mut self, symbol: &str) -> Result<bool, Error> {
        self.trivia()?;
        if let Some(rest) = self.0.strip_prefix(symbol) {
            self.0 = rest;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn require(&mut self, symbol: &str) -> Result<(), Error> {
        self.take(symbol)?.then_some(()).ok_or(Error::Syntax)
    }

    fn name(&mut self) -> Result<String, Error> {
        self.trivia()?;
        if !self
            .0
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        {
            return Err(Error::Syntax);
        }
        let length = self
            .0
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if length > MAX_NAME {
            return Err(Error::Limit);
        }
        let (name, rest) =
            self.0.split_at_checked(length).ok_or(Error::Syntax)?;
        self.0 = rest;
        Ok(name.to_owned())
    }

    fn domain(&mut self) -> Result<BTreeSet<String>, Error> {
        self.require("=")?;
        let mut values = BTreeSet::new();
        loop {
            if values.len() >= MAX_DOMAIN {
                return Err(Error::Limit);
            }
            if !values.insert(self.name()?) {
                return Err(Error::Duplicate);
            }
            if !self.take("|")? {
                return Ok(values);
            }
        }
    }

    fn arguments<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, Error>,
    ) -> Result<Vec<T>, Error> {
        self.require("(")?;
        let mut args = Vec::new();
        loop {
            if args.len() >= MAX_ARITY {
                return Err(Error::Limit);
            }
            args.push(item(self)?);
            if !self.take(",")? {
                self.require(")")?;
                return Ok(args);
            }
        }
    }

    fn literal(&mut self) -> Result<Literal, Error> {
        let polarity = if self.take("!")? {
            Polarity::Refute
        } else {
            Polarity::Support
        };
        let predicate = self.name()?;
        let arguments = self.arguments(|tokens| {
            if tokens.take("?")? {
                Ok(Term::Variable(tokens.name()?))
            } else {
                Ok(Term::Constant(tokens.name()?))
            }
        })?;
        Ok(Literal {
            predicate,
            polarity,
            arguments,
        })
    }

    fn clause(&mut self) -> Result<Clause, Error> {
        self.require(":")?;
        let head = self.literal()?;
        self.require(":-")?;
        let mut body = BTreeSet::new();
        loop {
            if body.len() >= MAX_BODY {
                return Err(Error::Limit);
            }
            if !body.insert(self.literal()?) {
                return Err(Error::Duplicate);
            }
            if !self.take(",")? {
                return Ok(Clause { head, body });
            }
        }
    }
}

fn declare<T>(
    table: &mut BTreeMap<String, T>,
    name: String,
    value: T,
) -> Result<(), Error> {
    if table.insert(name, value).is_some() {
        return Err(Error::Duplicate);
    }
    Ok(())
}

pub(super) fn parse(text: &str) -> Result<Schema, Error> {
    if text.len() > MAX_SOURCE {
        return Err(Error::Limit);
    }
    let mut tokens = Tokens(text);
    let mut schema = Schema::default();
    loop {
        tokens.trivia()?;
        if tokens.0.is_empty() {
            return Ok(schema);
        }
        let kind = tokens.name()?;
        let name = tokens.name()?;
        match kind.as_str() {
            "domain" => declare(&mut schema.domains, name, tokens.domain()?)?,
            "input" | "output" => declare(
                &mut schema.predicates,
                name,
                Signature {
                    input: kind == "input",
                    domains: tokens.arguments(Tokens::name)?,
                },
            )?,
            "rule" => declare(&mut schema.clauses, name, tokens.clause()?)?,
            _ => return Err(Error::Syntax),
        }
        tokens.require(";")?;
    }
}

impl Literal {
    fn write(&self, out: &mut String) {
        if self.polarity == Polarity::Refute {
            out.push('!');
        }
        out.push_str(&self.predicate);
        out.push('(');
        for (index, term) in self.arguments.iter().enumerate() {
            if index != 0 {
                out.push(',');
            }
            match term {
                Term::Variable(name) => {
                    out.push('?');
                    out.push_str(name);
                },
                Term::Constant(name) => out.push_str(name),
            }
        }
        out.push(')');
    }
}

impl Program {
    /// Canonical GOL rules block body, independent of comments and source
    /// order. Names, including variable names, remain part of the identity.
    pub fn source(&self) -> String {
        self.schema.source()
    }
}

impl Schema {
    pub(super) fn source(&self) -> String {
        let mut text = String::new();
        for (name, domain) in &self.domains {
            text.push_str("domain ");
            text.push_str(name);
            text.push('=');
            for (index, value) in domain.iter().enumerate() {
                if index != 0 {
                    text.push('|');
                }
                text.push_str(value);
            }
            text.push(';');
        }
        for (name, sig) in &self.predicates {
            text.push_str(if sig.input { "input " } else { "output " });
            text.push_str(name);
            text.push('(');
            text.push_str(&sig.domains.join(","));
            text.push_str(");");
        }
        for (name, clause) in &self.clauses {
            text.push_str("rule ");
            text.push_str(name);
            text.push(':');
            clause.head.write(&mut text);
            text.push_str(":-");
            for (index, literal) in clause.body.iter().enumerate() {
                if index != 0 {
                    text.push(',');
                }
                literal.write(&mut text);
            }
            text.push(';');
        }
        text
    }
}
