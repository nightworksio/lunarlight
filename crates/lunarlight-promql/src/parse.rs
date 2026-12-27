//! A query read into its tree, and checked as it is built.

mod length;
mod selector;

use crate::ast::{
    Aggregate, Aggregator, Arithmetic, Binary, Call, Compare, Expr, Many, Matching, Node, Operator,
    Set,
};
use crate::error::Kind;
use crate::function::{Does, EXPERIMENTAL, FUNCTIONS, Function, Type};
use crate::lex::{Fault, NO_METRIC, Placed, Token, lex};
use crate::limits::Limits;
use crate::matcher::Expression;

/// How strongly `^` holds its operands, more than a sign before one does.
const POWER: u8 = 6;

/// How strongly the operator that holds its operands least does.
const WEAKEST: u8 = 1;

/// A query read.
#[derive(Debug, Clone)]
pub(crate) struct Tree {
    /// The expression the query is.
    pub(crate) root: Expr,
    /// How many selectors it has, which are numbered below this.
    pub(crate) selectors: usize,
}

/// `query` read into its tree.
pub(crate) fn parse(query: &str, limits: Limits) -> Result<Tree, Fault> {
    if query.len() > limits.most_query_bytes() {
        let most = limits.most_query_bytes();
        return Err((Kind::TooLong { most }, 0));
    }
    let mut parser = Parser {
        query,
        tokens: lex(query)?,
        next: 0,
        limits,
        level: 0,
        selectors: 0,
        expressions: 0,
    };
    let root = parser.expression(WEAKEST)?;
    match parser.token() {
        Token::End => Ok(Tree {
            root,
            selectors: parser.selectors,
        }),
        _ => Err((Kind::Syntax, parser.at())),
    }
}

/// A query being read.
struct Parser<'q> {
    query: &'q str,
    tokens: Vec<Placed>,
    /// The token that is read next.
    next: usize,
    limits: Limits,
    /// How many expressions are being read, each within the one before it.
    level: usize,
    /// How many selectors were read.
    selectors: usize,
    /// How many regular expressions were read.
    expressions: usize,
}

impl Parser<'_> {
    /// The token that is read next.
    fn token(&self) -> &Token {
        self.tokens
            .get(self.next)
            .map_or(&Token::End, |placed| &placed.what)
    }

    /// The byte that token starts at.
    fn at(&self) -> usize {
        self.tokens
            .get(self.next)
            .map_or(self.query.len(), |placed| placed.at)
    }

    /// Goes past that token.
    fn go(&mut self) {
        self.next = self.next.saturating_add(1);
    }

    /// That the query is not written as one is, at the token read next.
    fn unwritten<T>(&self) -> Result<T, Fault> {
        Err((Kind::Syntax, self.at()))
    }

    /// Whether the next token is `sign`.
    fn sees(&self, sign: &str) -> bool {
        matches!(self.token(), Token::Sign(found) if *found == sign)
    }

    /// Whether the next token is `sign`, which is then gone past.
    fn takes(&mut self, sign: &str) -> bool {
        let taken = self.sees(sign);
        if taken {
            self.go();
        }
        taken
    }

    /// Goes past `sign`, which has to be next.
    fn wants(&mut self, sign: &str) -> Result<(), Fault> {
        if self.takes(sign) {
            Ok(())
        } else {
            self.unwritten()
        }
    }

    /// The one of `words` that is next, which is then gone past.
    fn word(&mut self, words: &[&str]) -> Option<&'static str> {
        let Token::Word(word) = self.token() else {
            return None;
        };
        let word = *word;
        words.contains(&word).then(|| {
            self.go();
            word
        })
    }

    /// The text that has to be next.
    fn text(&mut self) -> Result<String, Fault> {
        let Token::Text(text) = self.token() else {
            return self.unwritten();
        };
        let text = text.clone();
        self.go();
        Ok(text)
    }

    /// Counts one more level of nesting, before it is read: the reader calls
    /// itself for each, and has only so much stack.
    fn enter(&mut self) -> Result<(), Fault> {
        self.level = self.level.saturating_add(1);
        self.held(self.level)
    }

    /// That `depth` is no more than is read.
    fn held(&self, depth: usize) -> Result<(), Fault> {
        let most = self.limits.most_depth();
        if depth > most {
            return Err((Kind::TooDeep { most }, self.at()));
        }
        Ok(())
    }

    /// How deep what holds something `within` deep is, no more than is read.
    fn deeper(&self, within: usize) -> Result<usize, Fault> {
        let depth = within.saturating_add(1);
        self.held(depth)?;
        Ok(depth)
    }

    /// The expression `node` at `at`, whose operands are at most `within`
    /// deep.
    fn made(&self, at: usize, gives: Type, within: usize, node: Node) -> Result<Expr, Fault> {
        Ok(Expr {
            at,
            depth: self.deeper(within)?,
            gives,
            node,
        })
    }

    /// An expression, up to an operator that holds its operands less than
    /// `weakest` does.
    fn expression(&mut self, weakest: u8) -> Result<Expr, Fault> {
        self.enter()?;
        let mut left = self.signed()?;
        while let Some((operator, strength)) = operator(self.token()) {
            if strength < weakest {
                break;
            }
            let at = self.at();
            self.go();
            let as_number = self.word(&["bool"]).is_some();
            let matching = self.matching()?;
            // `2 ^ 3 ^ 2` is two to the ninth, and every other operator
            // takes the nearest on its left first.
            let right = self.expression(if strength == POWER {
                strength
            } else {
                strength.saturating_add(1)
            })?;
            left = self.binary(
                at,
                Binary {
                    operator,
                    left,
                    right,
                    as_number,
                    matching,
                },
            )?;
        }
        self.level = self.level.saturating_sub(1);
        Ok(left)
    }

    /// Which series an operator matches, as is written after it.
    fn matching(&mut self) -> Result<Matching, Fault> {
        let mut matching = Matching::default();
        if let Some(word) = self.word(&["on", "ignoring"]) {
            matching.on = word == "on";
            matching.labels = self.labels()?;
            if let Some(word) = self.word(&["group_left", "group_right"]) {
                matching.many = if word == "group_left" {
                    Many::Left
                } else {
                    Many::Right
                };
                if self.sees("(") {
                    matching.taken = self.labels()?;
                }
            }
        }
        let at = self.at();
        match self.word(&["fill", "fill_left", "fill_right"]) {
            Some(name) => Err((Kind::Experimental { name }, at)),
            None => Ok(matching),
        }
    }

    /// `binary`, whose operator is at `at`, checked.
    fn binary(&self, at: usize, binary: Binary) -> Result<Expr, Fault> {
        for side in [&binary.left, &binary.right] {
            if !matches!(side.gives, Type::Scalar | Type::Vector) {
                return Err((Kind::Type, side.at));
            }
        }
        let vectors = [&binary.left, &binary.right].map(|side| side.gives == Type::Vector);
        let compares = matches!(binary.operator, Operator::Compare(_));
        let trims = matches!(binary.operator, Operator::Trim(_));
        let sets = matches!(binary.operator, Operator::Set(_));
        let matching = &binary.matching;
        let refused = (binary.as_number && !compares)
            || (vectors == [false, false] && ((compares && !binary.as_number) || trims))
            || (vectors != [true, true] && (sets || !matching.labels.is_empty()))
            || (sets && matching.many != Many::Neither)
            || (matching.on
                && matching
                    .labels
                    .iter()
                    .any(|label| matching.taken.contains(label)));
        if refused {
            return Err((Kind::Matching, at));
        }
        let gives = if vectors == [false, false] {
            Type::Scalar
        } else {
            Type::Vector
        };
        let within = binary.left.depth.max(binary.right.depth);
        self.made(
            binary.left.at,
            gives,
            within,
            Node::Binary(Box::new(binary)),
        )
    }

    /// The names of labels between parentheses.
    fn labels(&mut self) -> Result<Vec<String>, Fault> {
        self.wants("(")?;
        let mut labels = Vec::new();
        while !self.takes(")") {
            let at = self.at();
            let label = match self.token() {
                Token::Text(text) => {
                    let text = text.clone();
                    self.go();
                    text
                }
                Token::Name(_) => self.spelled(),
                // The one word Prometheus' grammar leaves out here.
                Token::Word(word) if *word != "without" => self.spelled(),
                _ => return self.unwritten(),
            };
            if label.is_empty() {
                return Err((Kind::Label, at));
            }
            labels.push(label);
            if !self.sees(")") {
                self.wants(",")?;
            }
        }
        Ok(labels)
    }

    /// The next token as the query spells it, which is then gone past.
    fn spelled(&mut self) -> String {
        let spelled = self
            .tokens
            .get(self.next)
            .and_then(|placed| self.query.get(placed.at..placed.end))
            .unwrap_or_default()
            .to_owned();
        self.go();
        spelled
    }

    /// An expression with any signs before it.
    fn signed(&mut self) -> Result<Expr, Fault> {
        let at = self.at();
        let negative = self.takes("-");
        if !negative && !self.takes("+") {
            let first = self.primary()?;
            return self.modified(first);
        }
        // `-1 ^ 2` is minus one, and `-1 * 2` has the sign before the 1.
        let mut signed = self.expression(POWER)?;
        if let Node::Number(value) = &mut signed.node {
            if negative {
                *value = -*value;
            }
            signed.at = at;
            return Ok(signed);
        }
        if !matches!(signed.gives, Type::Scalar | Type::Vector) {
            return Err((Kind::Type, signed.at));
        }
        self.made(
            at,
            signed.gives,
            signed.depth,
            Node::Signed(negative, Box::new(signed)),
        )
    }

    /// An expression with no operator of its own.
    fn primary(&mut self) -> Result<Expr, Fault> {
        let at = self.at();
        let node = match self.token() {
            Token::Number(value) => Node::Number(*value),
            Token::Length(milliseconds) => Node::Number(length::seconds(*milliseconds)),
            Token::Text(_) => {
                let text = self.text()?;
                return self.made(at, Type::Text, 0, Node::Text(text));
            }
            Token::Sign("(") => {
                self.go();
                let within = self.expression(WEAKEST)?;
                self.wants(")")?;
                return self.made(
                    at,
                    within.gives,
                    within.depth,
                    Node::Paren(Box::new(within)),
                );
            }
            Token::Sign("{") => return self.selector(None, at),
            Token::Word(word) => {
                let word = *word;
                return self.worded(word, at);
            }
            Token::Name(_) => {
                let name = self.spelled();
                return if self.sees("(") {
                    self.call(&name, at)
                } else {
                    self.selector(Some(name), at)
                };
            }
            Token::Sign(_) | Token::End => return self.unwritten(),
        };
        self.go();
        self.made(at, Type::Scalar, 0, node)
    }

    /// What `word`, which is next, starts: an aggregation, a function, or a
    /// selector of the metric it is the name of.
    fn worded(&mut self, word: &'static str, at: usize) -> Result<Expr, Fault> {
        if NO_METRIC.contains(&word) {
            return self.unwritten();
        }
        let name = self.spelled();
        let opens = self.sees("(");
        let grouped = matches!(self.token(), Token::Word("by" | "without"));
        if opens && let Some(name) = experimental(word) {
            return Err((Kind::Experimental { name }, at));
        }
        if opens || grouped {
            if matches!(word, "limitk" | "limit_ratio") {
                return Err((Kind::Experimental { name: word }, at));
            }
            if let Some(by) = aggregator(word) {
                return self.aggregate(by, at);
            }
        }
        self.selector(Some(name), at)
    }

    /// The arguments between parentheses.
    fn arguments(&mut self) -> Result<Vec<Expr>, Fault> {
        self.wants("(")?;
        let mut arguments = Vec::new();
        if self.takes(")") {
            return Ok(arguments);
        }
        loop {
            arguments.push(self.expression(WEAKEST)?);
            if self.takes(")") {
                return Ok(arguments);
            }
            self.wants(",")?;
        }
    }

    /// The labels an aggregation groups by, and whether they are those left
    /// out; none where it does not say.
    fn grouping(&mut self) -> Result<Option<(bool, Vec<String>)>, Fault> {
        match self.word(&["by", "without"]) {
            Some(word) => Ok(Some((word == "without", self.labels()?))),
            None => Ok(None),
        }
    }

    /// The aggregation `by`, whose word is at `at` and was read.
    fn aggregate(&mut self, by: Aggregator, at: usize) -> Result<Expr, Fault> {
        let before = self.grouping()?;
        let mut arguments = self.arguments()?;
        let grouping = match before {
            Some(grouping) => Some(grouping),
            None => self.grouping()?,
        };
        let (without, labels) = grouping.unwrap_or_default();
        let of = arguments.pop();
        let parameter = arguments.pop();
        let wanted = match by {
            Aggregator::Top | Aggregator::Bottom | Aggregator::Quantile => Some(Type::Scalar),
            Aggregator::CountValues => Some(Type::Text),
            _ => None,
        };
        let Some(of) =
            of.filter(|_| arguments.is_empty() && parameter.is_some() == wanted.is_some())
        else {
            return Err((Kind::Arguments, at));
        };
        if let (Some(parameter), Some(wanted)) = (&parameter, wanted) {
            typed(parameter, wanted)?;
            named(parameter)?;
        }
        typed(&of, Type::Vector)?;
        let within = parameter
            .as_ref()
            .map_or(of.depth, |parameter| of.depth.max(parameter.depth));
        self.made(
            at,
            Type::Vector,
            within,
            Node::Aggregate(Box::new(Aggregate {
                by,
                without,
                labels,
                parameter,
                of,
            })),
        )
    }

    /// The call of the function `name`, which is at `at` and was read.
    fn call(&mut self, name: &str, at: usize) -> Result<Expr, Fault> {
        if let Some(name) = experimental(name) {
            return Err((Kind::Experimental { name }, at));
        }
        let function: &'static Function = FUNCTIONS
            .iter()
            .find(|function| function.name == name)
            .ok_or((Kind::UnknownFunction, at))?;
        let arguments = self.arguments()?;
        let fits = function.more || arguments.len() <= function.takes.len();
        if arguments.len() < function.fewest || !fits {
            return Err((Kind::Arguments, at));
        }
        // Whatever is given past those it takes is of the last one's type.
        let last = function.takes.last().into_iter().cycle();
        for (argument, wanted) in arguments.iter().zip(function.takes.iter().chain(last)) {
            typed(argument, *wanted)?;
        }
        // Both that set a label name it second, and `label_join` those it
        // joins from the fourth on.
        let labels = match function.does {
            Does::LabelReplace => arguments.get(1..2),
            Does::LabelJoin => arguments.get(1..),
            _ => None,
        };
        for (place, label) in labels.unwrap_or_default().iter().enumerate() {
            if place != 1 {
                named(label)?;
            }
        }
        // It is the last of the five that `label_replace` takes, and a text.
        let expression = match (function.does, arguments.last().map(Expr::bare)) {
            (
                Does::LabelReplace,
                Some(Expr {
                    node: Node::Text(text),
                    at,
                    ..
                }),
            ) => Some(
                self.compiled(|most| Expression::whole(text, most))
                    .map_err(|kind| (kind, *at))?,
            ),
            _ => None,
        };
        let within = arguments.iter().map(|it| it.depth).max().unwrap_or(0);
        self.made(
            at,
            function.gives,
            within,
            Node::Call(Box::new(Call {
                function,
                arguments,
                expression,
            })),
        )
    }

    /// What `made` makes of a regular expression in the memory it is told it
    /// may take, one more being counted before it is compiled.
    fn compiled<T>(&mut self, made: impl FnOnce(usize) -> Result<T, Kind>) -> Result<T, Kind> {
        let most = self.limits.most_expressions();
        if self.expressions >= most {
            return Err(Kind::TooManyRegexes { most });
        }
        self.expressions = self.expressions.saturating_add(1);
        made(self.limits.most_compiled())
    }
}

/// That `expression` answers `wanted`.
fn typed(expression: &Expr, wanted: Type) -> Result<(), Fault> {
    if expression.gives == wanted {
        Ok(())
    } else {
        Err((Kind::Type, expression.at))
    }
}

/// That `label`, where it is a text, is the name of a label: any but an
/// empty one.
fn named(label: &Expr) -> Result<(), Fault> {
    match &label.bare().node {
        Node::Text(text) if text.is_empty() => Err((Kind::Label, label.at)),
        _ => Ok(()),
    }
}

/// The function called `name` that Prometheus has as an experiment.
fn experimental(name: &str) -> Option<&'static str> {
    EXPERIMENTAL.iter().copied().find(|known| *known == name)
}

/// The aggregation `word` is.
fn aggregator(word: &str) -> Option<Aggregator> {
    Some(match word {
        "sum" => Aggregator::Sum,
        "avg" => Aggregator::Average,
        "count" => Aggregator::Count,
        "min" => Aggregator::Least,
        "max" => Aggregator::Most,
        "group" => Aggregator::Group,
        "stddev" => Aggregator::Deviation,
        "stdvar" => Aggregator::Variance,
        "topk" => Aggregator::Top,
        "bottomk" => Aggregator::Bottom,
        "count_values" => Aggregator::CountValues,
        "quantile" => Aggregator::Quantile,
        _ => return None,
    })
}

/// The operator `token` is, and how strongly it holds its operands.
fn operator(token: &Token) -> Option<(Operator, u8)> {
    let (Token::Sign(written) | Token::Word(written)) = token else {
        return None;
    };
    let compare = |by| (Operator::Compare(by), 3);
    Some(match *written {
        "or" => (Operator::Set(Set::Or), WEAKEST),
        "and" => (Operator::Set(Set::And), 2),
        "unless" => (Operator::Set(Set::Unless), 2),
        "==" => compare(Compare::Equal),
        "!=" => compare(Compare::NotEqual),
        "<" => compare(Compare::Less),
        "<=" => compare(Compare::AtMost),
        ">" => compare(Compare::More),
        ">=" => compare(Compare::AtLeast),
        "</" => (Operator::Trim("</"), 3),
        ">/" => (Operator::Trim(">/"), 3),
        "bitand" => (Operator::Arithmetic(Arithmetic::And), 5),
        "bitor" => (Operator::Arithmetic(Arithmetic::Or), 5),
        "bitxor" => (Operator::Arithmetic(Arithmetic::Xor), 5),
        "atan2" => (Operator::Arithmetic(Arithmetic::Atan2), 5),
        sign => {
            let (by, strength) = arithmetic(sign)?;
            (Operator::Arithmetic(by), strength)
        }
    })
}

/// The arithmetic `sign` is, in an expression as in a length of time, and
/// how strongly it holds its operands.
fn arithmetic(sign: &str) -> Option<(Arithmetic, u8)> {
    Some(match sign {
        "+" => (Arithmetic::Add, 4),
        "-" => (Arithmetic::Subtract, 4),
        "*" => (Arithmetic::Multiply, 5),
        "/" => (Arithmetic::Divide, 5),
        "%" => (Arithmetic::Remainder, 5),
        "^" => (Arithmetic::Power, POWER),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
