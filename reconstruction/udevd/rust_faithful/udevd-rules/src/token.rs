use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Key name (e.g., "ACTION", "KERNEL", "SUBSYSTEM")
    Key(String),
    /// Operator (==, !=, =, +=, :=)
    Operator(Operator),
    /// Value string (may contain shell-style patterns)
    Value(String),
    /// Assignment operator (=, +=, :=)
    Assignment(AssignmentOp),
    /// Comma separator
    Comma,
    /// End of rule
    End,
    /// Comment
    Comment(String),
    /// Whitespace
    Whitespace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    /// == (match equality)
    MatchEqual,
    /// != (match inequality)
    MatchNotEqual,
    /// =~ (match regex)
    MatchRegex,
    /// !~ (match not regex)
    MatchNotRegex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentOp {
    /// = (simple assignment)
    Assign,
    /// += (append)
    Append,
    /// := (final assignment, cannot be overridden)
    FinalAssign,
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Operator::MatchEqual => write!(f, "=="),
            Operator::MatchNotEqual => write!(f, "!="),
            Operator::MatchRegex => write!(f, "=~"),
            Operator::MatchNotRegex => write!(f, "!~"),
        }
    }
}

impl fmt::Display for AssignmentOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssignmentOp::Assign => write!(f, "="),
            AssignmentOp::Append => write!(f, "+="),
            AssignmentOp::FinalAssign => write!(f, ":="),
        }
    }
}

impl Token {
    pub fn is_match_operator(&self) -> bool {
        matches!(self, Token::Operator(Operator::MatchEqual | Operator::MatchNotEqual | Operator::MatchRegex | Operator::MatchNotRegex))
    }

    pub fn is_assignment_operator(&self) -> bool {
        matches!(self, Token::Assignment(_))
    }
}