use std::path::Path;
use nom::{
    IResult, Parser,
    bytes::complete::{tag, take_until, take_while1, is_not},
    character::complete::{char, multispace0, multispace1, alpha1, alphanumeric1, one_of, none_of},
    combinator::{map, opt, recognize, value, all_consuming},
    sequence::{delimited, preceded, terminated, pair, tuple},
    multi::{many0, many1, separated_list0, separated_list1},
    branch::alt,
    error::{context, ErrorKind, ParseError},
};

use crate::token::{Token, Operator, AssignmentOp};

/// Parse a rules file
pub fn parse_rules_file(path: &Path) -> anyhow::Result<Vec<Rule>> {
    let content = std::fs::read_to_string(path)?;
    let (_, rules) = all_consuming(parse_ruleset).parse(&content)
        .map_err(|e| anyhow::anyhow!("Failed to parse {}: {}", path.display(), e))?;
    Ok(rules)
}

fn parse_ruleset(input: &str) -> IResult<&str, Vec<Rule>> {
    many0(parse_rule).parse(input)
}

fn parse_rule(input: &str) -> IResult<&str, Rule> {
    let (input, _) = multispace0(input)?;
    let (input, tokens) = separated_list1(multispace1, parse_token).parse(input)?;
    let (input, _) = multispace0(input)?;
    Ok((input, Rule::from_tokens(tokens)))
}

fn parse_token(input: &str) -> IResult<&str, Token> {
    alt((
        parse_comment,
        parse_match_token,
        parse_assignment_token,
    )).parse(input)
}

fn parse_comment(input: &str) -> IResult<&str, Token> {
    map(
        preceded(tag("#"), take_until("\n")),
        |s: &str| Token::Comment(s.trim().to_string())
    ).parse(input)
}

fn parse_match_token(input: &str) -> IResult<&str, Token> {
    let (input, key) = parse_key(input)?;
    let (input, _) = multispace0(input)?;
    let (input, op) = parse_match_operator(input)?;
    let (input, _) = multispace0(input)?;
    let (input, value) = parse_value(input)?;
    Ok((input, Token::Value(value)))
}

fn parse_assignment_token(input: &str) -> IResult<&str, Token> {
    let (input, key) = parse_key(input)?;
    let (input, _) = multispace0(input)?;
    let (input, op) = parse_assignment_operator(input)?;
    let (input, _) = multispace0(input)?;
    let (input, value) = parse_value(input)?;
    Ok((input, Token::Assignment(op)))
}

fn parse_key(input: &str) -> IResult<&str, String> {
    map(
        recognize(pair(
            alt((alpha1, tag("_"))),
            many0(alt((alphanumeric1, tag("_")))),
        )),
        |s: &str| s.to_string()
    ).parse(input)
}

fn parse_match_operator(input: &str) -> IResult<&str, Operator> {
    alt((
        value(Operator::MatchEqual, tag("==")),
        value(Operator::MatchNotEqual, tag("!=")),
        value(Operator::MatchRegex, tag("=~")),
        value(Operator::MatchNotRegex, tag("!~")),
    )).parse(input)
}

fn parse_assignment_operator(input: &str) -> IResult<&str, AssignmentOp> {
    alt((
        value(AssignmentOp::Assign, tag("=")),
        value(AssignmentOp::Append, tag("+=")),
        value(AssignmentOp::FinalAssign, tag(":=")),
    )).parse(input)
}

fn parse_value(input: &str) -> IResult<&str, String> {
    alt((
        parse_quoted_value,
        parse_unquoted_value,
    )).parse(input)
}

fn parse_quoted_value(input: &str) -> IResult<&str, String> {
    let (input, _) = char('"')(input)?;
    let (input, content) = take_until("\"")(input)?;
    let (input, _) = char('"')(input)?;
    Ok((input, content.to_string()))
}

fn parse_unquoted_value(input: &str) -> IResult<&str, String> {
    map(
        take_while1(|c: char| !c.is_whitespace() && c != ',' && c != '#'),
        |s: &str| s.to_string()
    ).parse(input)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub match_tokens: Vec<RuleToken>,
    pub assign_tokens: Vec<RuleToken>,
    pub comment: Option<String>,
    pub line_number: usize,
}

impl Rule {
    pub fn from_tokens(tokens: Vec<Token>) -> Self {
        let mut match_tokens = Vec::new();
        let mut assign_tokens = Vec::new();
        let mut comment = None;

        for token in tokens {
            match token {
                Token::Comment(c) => comment = Some(c),
                Token::Key(key) => {
                    match_tokens.push(RuleToken::Match { key, op: Operator::MatchEqual, value: String::new() });
                }
                Token::Operator(op) => {
                    if let Some(last) = match_tokens.last_mut() {
                        if let RuleToken::Match { op: ref mut last_op, .. } = last {
                            *last_op = op;
                        }
                    }
                }
                Token::Value(value) => {
                    if let Some(last) = match_tokens.last_mut() {
                        if let RuleToken::Match { value: ref mut last_value, .. } = last {
                            *last_value = value;
                        }
                    }
                }
                Token::Assignment(op) => {
                    if let Some(last) = match_tokens.last_mut() {
                        if let RuleToken::Match { key, op: _, value } = last {
                            let key = key.clone();
                            let value = value.clone();
                            *last = RuleToken::Assign { key, op, value };
                        }
                    }
                }
                _ => {}
            }
        }

        // Separate match and assignment tokens
        let mut new_match_tokens = Vec::new();
        for token in match_tokens {
            match token {
                RuleToken::Match { .. } => new_match_tokens.push(token),
                RuleToken::Assign { .. } => assign_tokens.push(token),
            }
        }

        Self {
            match_tokens: new_match_tokens,
            assign_tokens,
            comment,
            line_number: 0,
        }
    }

    pub fn matches(&self, device: &DeviceProperties) -> bool {
        self.match_tokens.iter().all(|token| token.matches(device))
    }

    pub fn apply(&self, device: &mut DeviceProperties) {
        for token in &self.assign_tokens {
            token.apply(device);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleToken {
    Match {
        key: String,
        op: Operator,
        value: String,
    },
    Assign {
        key: String,
        op: AssignmentOp,
        value: String,
    },
}

impl RuleToken {
    pub fn matches(&self, device: &DeviceProperties) -> bool {
        match self {
            RuleToken::Match { key, op, value } => {
                let device_value = device.get(key);
                match op {
                    Operator::MatchEqual => device_value == Some(value.as_str()),
                    Operator::MatchNotEqual => device_value != Some(value.as_str()),
                    Operator::MatchRegex => {
                        regex::Regex::new(value).map(|re| re.is_match(device_value.unwrap_or(""))).unwrap_or(false)
                    }
                    Operator::MatchNotRegex => {
                        regex::Regex::new(value).map(|re| !re.is_match(device_value.unwrap_or(""))).unwrap_or(true)
                    }
                }
            }
            RuleToken::Assign { .. } => true,
        }
    }

    pub fn apply(&self, device: &mut DeviceProperties) {
        match self {
            RuleToken::Assign { key, op, value } => {
                match op {
                    AssignmentOp::Assign => device.set(key.clone(), value.clone()),
                    AssignmentOp::Append => device.append(key.clone(), value.clone()),
                    AssignmentOp::FinalAssign => {
                        if !device.has(key) {
                            device.set(key.clone(), value.clone());
                        }
                    }
                }
            }
            RuleToken::Match { .. } => {}
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DeviceProperties {
    pub properties: ahash::AHashMap<String, String>,
    pub tags: ahash::AHashSet<String>,
    pub symlinks: Vec<String>,
}

impl DeviceProperties {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.properties.get(key).map(|s| s.as_str())
    }

    pub fn set(&mut self, key: String, value: String) {
        self.properties.insert(key, value);
    }

    pub fn append(&mut self, key: String, value: String) {
        let entry = self.properties.entry(key).or_default();
        if !entry.is_empty() {
            entry.push(' ');
        }
        entry.push_str(&value);
    }

    pub fn has(&self, key: &str) -> bool {
        self.properties.contains_key(key)
    }

    pub fn add_tag(&mut self, tag: String) {
        self.tags.insert(tag);
    }

    pub fn add_symlink(&mut self, symlink: String) {
        self.symlinks.push(symlink);
    }
}