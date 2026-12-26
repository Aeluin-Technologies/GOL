//! Nonrecursive parser for one closed, nominal contract module.

use std::collections::BTreeSet;

use super::{
    Declaration, Declarations, Error, Fields, Kind, MAX_BODY, MAX_FIELDS,
    MAX_NAME, MAX_TYPES, Requirements,
};
use crate::{Classification, ModuleVersion, Name, QualifiedName};

pub(super) fn parse(
    text: &str,
) -> Result<(ModuleVersion, Declarations), Error> {
    if text.len() > MAX_BODY {
        return Err(Error::Limit);
    }
    let mut input = Input {
        rest: text,
        annotations: 256,
    };
    input.expect_word("module")?;
    let module = input.path()?.into();
    input.expect_word("version")?;
    input.expect_token("\"")?;
    let (version, tail) = input.rest.split_once('"').ok_or(Error::Syntax)?;
    if version.len() > MAX_NAME {
        return Err(Error::Limit);
    }
    let pin = ModuleVersion::new(
        module,
        version.parse().map_err(|_| Error::Syntax)?,
    );
    input.rest = tail;
    input.expect_token(";")?;
    let mut types = Declarations::new();
    while !input.skip()?.is_empty() {
        if types.len() == MAX_TYPES {
            return Err(Error::Limit);
        }
        let keyword = input.word()?;
        let name = input.name()?;
        let declaration = input.declaration(keyword)?;
        if types.insert(name, declaration).is_some() {
            return Err(Error::Duplicate);
        }
    }
    if types.is_empty() {
        return Err(Error::Syntax);
    }
    Ok((pin, types))
}

struct Input<'a> {
    rest: &'a str,
    annotations: usize,
}

impl<'a> Input<'a> {
    fn skip(&mut self) -> Result<&'a str, Error> {
        loop {
            self.rest = self.rest.trim_start_matches([' ', '\n', '\r', '\t']);
            if let Some(line) = self.rest.strip_prefix("//") {
                self.rest =
                    line.split_once(['\r', '\n']).map_or("", |(_, tail)| tail);
            } else if let Some(comment) = self.rest.strip_prefix("/*") {
                self.rest = comment.split_once("*/").ok_or(Error::Syntax)?.1;
            } else {
                return Ok(self.rest);
            }
        }
    }

    fn take(&mut self, token: &str) -> Result<bool, Error> {
        if let Some(tail) = self.skip()?.strip_prefix(token) {
            self.rest = tail;
            return Ok(true);
        }
        Ok(false)
    }

    fn expect_token(&mut self, token: &str) -> Result<(), Error> {
        self.take(token)?.then_some(()).ok_or(Error::Syntax)
    }

    fn word(&mut self) -> Result<&'a str, Error> {
        let start = self.skip()?;
        self.rest = start.trim_start_matches(|c: char| {
            c == '_' || c.is_ascii_alphanumeric()
        });
        let length = start.len() - self.rest.len();
        if length > MAX_NAME {
            return Err(Error::Limit);
        }
        if length == 0 {
            return Err(Error::Syntax);
        }
        start.get(..length).ok_or(Error::Syntax)
    }

    fn expect_word(&mut self, word: &str) -> Result<(), Error> {
        (self.word()? == word).then_some(()).ok_or(Error::Syntax)
    }

    fn keyword(&mut self, keyword: &str) -> Result<bool, Error> {
        if !self.skip()?.starts_with(keyword) {
            return Ok(false);
        }
        self.expect_word(keyword)?;
        Ok(true)
    }

    fn name(&mut self) -> Result<Name, Error> {
        self.word()?.parse().map_err(|_| Error::Syntax)
    }

    fn path(&mut self) -> Result<QualifiedName, Error> {
        let mut path = self.word()?.to_owned();
        while self.take(".")? {
            path.push('.');
            path.push_str(self.word()?);
            if path.len() > MAX_NAME {
                return Err(Error::Limit);
            }
        }
        path.parse().map_err(|_| Error::Syntax)
    }

    fn number(&mut self) -> Result<i64, Error> {
        let start = self.skip()?;
        self.rest = start
            .strip_prefix('-')
            .unwrap_or(start)
            .trim_start_matches(|c: char| c.is_ascii_digit());
        let number = start
            .get(..start.len() - self.rest.len())
            .ok_or(Error::Syntax)?;
        number.parse().map_err(|_| Error::Syntax)
    }

    fn declaration(&mut self, keyword: &str) -> Result<Declaration, Error> {
        match keyword {
            "refine" => {
                self.expect_token("=")?;
                let base = self.name()?;
                self.expect_token("[")?;
                let low = self.number()?;
                self.expect_token("..")?;
                let high = self.number()?;
                self.expect_token("]")?;
                self.terminated(Kind::Refine { base, low, high })
            },
            "instantiate" => {
                self.expect_token("=")?;
                let template = self.name()?;
                self.expect_token("<")?;
                let argument = self.name()?;
                self.expect_token(">")?;
                self.terminated(Kind::Instance { template, argument })
            },
            "interface" => self.record(true),
            "record" if self.take("<")? => self.template(),
            "record" => self.record(false),
            "union" => Ok(Declaration {
                policy: self.policy()?,
                kind: Kind::Union(self.fields()?),
            }),
            _ => Err(Error::Syntax),
        }
    }

    fn terminated(&mut self, kind: Kind) -> Result<Declaration, Error> {
        let policy = self.policy()?;
        self.expect_token(";")?;
        Ok(Declaration { policy, kind })
    }

    fn record(&mut self, interface: bool) -> Result<Declaration, Error> {
        let extends =
            self.keyword("extends")?.then(|| self.name()).transpose()?;
        let mut implements = BTreeSet::new();
        if !interface && self.keyword("implements")? {
            loop {
                if !implements.insert(self.name()?) {
                    return Err(Error::Duplicate);
                }
                if !self.take(",")? {
                    break;
                }
            }
        }
        let policy = self.policy()?;
        let fields = self.fields()?;
        Ok(Declaration {
            policy,
            kind: Kind::Record {
                interface,
                extends,
                implements,
                fields,
            },
        })
    }

    fn template(&mut self) -> Result<Declaration, Error> {
        let parameter = self.name()?;
        self.expect_token(":")?;
        let bound = self.name()?;
        self.expect_token(">")?;
        let policy = self.policy()?;
        let fields = self.fields()?;
        Ok(Declaration {
            policy,
            kind: Kind::Template {
                parameter,
                bound,
                fields,
            },
        })
    }

    fn fields(&mut self) -> Result<Fields, Error> {
        self.expect_token("{")?;
        let mut fields = Fields::new();
        while !self.take("}")? {
            if fields.len() == MAX_FIELDS {
                return Err(Error::Limit);
            }
            let name = self.name()?;
            self.expect_token(":")?;
            if fields.insert(name, self.name()?).is_some() {
                return Err(Error::Duplicate);
            }
            self.expect_token(";")?;
        }
        if fields.is_empty() {
            return Err(Error::Syntax);
        }
        Ok(fields)
    }

    fn policy(&mut self) -> Result<Requirements, Error> {
        let mut result = Requirements::default();
        let mut labeled = false;
        while self.take("@")? {
            self.annotations =
                self.annotations.checked_sub(1).ok_or(Error::Limit)?;
            let key = self.word()?;
            self.expect_token("(")?;
            if key == "label" {
                if labeled {
                    return Err(Error::Duplicate);
                }
                result.flow.classification = self.label()?;
                labeled = true;
            } else {
                let set = match key {
                    "compartment" => &mut result.flow.compartments,
                    "destination" => result
                        .flow
                        .destinations
                        .get_or_insert_with(BTreeSet::new),
                    "purpose" => {
                        result.flow.purposes.get_or_insert_with(BTreeSet::new)
                    },
                    "requires" => &mut result.obligations,
                    _ => return Err(Error::Syntax),
                };
                if !set.insert(self.path()?) {
                    return Err(Error::Duplicate);
                }
            }
            self.expect_token(")")?;
        }
        Ok(result)
    }

    fn label(&mut self) -> Result<Classification, Error> {
        match self.word()? {
            "Public" => Ok(Classification::Public),
            "Internal" => Ok(Classification::Internal),
            "Confidential" => Ok(Classification::Confidential),
            "Restricted" => Ok(Classification::Restricted),
            _ => Err(Error::Syntax),
        }
    }
}
