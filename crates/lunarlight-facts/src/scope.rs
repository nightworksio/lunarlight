//! Which names are parameters where the reading is.
//!
//! A name in a function is its parameter unless something closer declares
//! the name again. A closure sees the names around it, and a function of
//! PHP sees none of them, so each language says what a function sees.

use std::collections::HashMap;

use crate::Kind;

/// What a function sees of the names around it.
pub(crate) enum Sees {
    /// None of them: a function of PHP, or a function item of Rust.
    #[cfg(any(feature = "php", feature = "rust"))]
    Nothing,
    /// All of them: a closure of JavaScript or Rust, or an arrow function of
    /// PHP.
    Everything,
    /// Those it names: the `use ($a)` of a closure of PHP.
    #[cfg(feature = "php")]
    Only(Vec<String>),
}

/// The names one function or one block declares.
struct Frame {
    /// The place of the function, where the frame is one's.
    function: Option<usize>,
    /// Each name, with its place among the function's parameters where it is
    /// one.
    names: HashMap<String, Option<usize>>,
    /// What is seen from outside the frame.
    sees: Sees,
}

/// The frames the reading is in, the innermost last.
#[derive(Default)]
pub(crate) struct Scopes {
    frames: Vec<Frame>,
}

impl Scopes {
    /// Enters the function at `place` among the declarations.
    pub(crate) fn function(&mut self, place: Option<usize>, sees: Sees) {
        self.frames.push(Frame {
            function: place,
            names: HashMap::new(),
            sees,
        });
    }

    /// Enters a block, which sees what is around it.
    #[cfg(any(feature = "rust", feature = "script"))]
    pub(crate) fn block(&mut self) {
        self.frames.push(Frame {
            function: None,
            names: HashMap::new(),
            sees: Sees::Everything,
        });
    }

    /// Leaves the innermost frame.
    pub(crate) fn leave(&mut self) {
        self.frames.pop();
    }

    /// Keeps that the innermost frame declares `name`: as the parameter at
    /// `parameter` of its function, or as a name of its own. A name it has
    /// already keeps what it is, as the `var a` of a function whose
    /// parameter is `a` is that parameter.
    pub(crate) fn declare(&mut self, name: &str, parameter: Option<usize>) {
        if let Some(frame) = self.frames.last_mut() {
            frame.names.entry(name.to_owned()).or_insert(parameter);
        }
    }

    /// Keeps that the innermost frame declares `name` as a name of its own
    /// from here on, whatever it was: the `let` of Rust.
    #[cfg(feature = "rust")]
    pub(crate) fn shadow(&mut self, name: &str) {
        if let Some(frame) = self.frames.last_mut() {
            frame.names.insert(name.to_owned(), None);
        }
    }

    /// Keeps that the innermost function declares `name` as a name of its
    /// own, wherever in it the name is declared: the `var` of JavaScript.
    #[cfg(feature = "script")]
    pub(crate) fn hoist(&mut self, name: &str) {
        let function = self
            .frames
            .iter_mut()
            .rev()
            .find(|frame| frame.function.is_some());
        if let Some(frame) = function {
            frame.names.entry(name.to_owned()).or_insert(None);
        }
    }

    /// What `name` is, where it is a parameter of a function the reading is
    /// in.
    pub(crate) fn parameter(&self, name: &str) -> Option<Kind> {
        for frame in self.frames.iter().rev() {
            if let Some(parameter) = frame.names.get(name) {
                let declaration = frame.function?;
                let index = (*parameter)?;
                return Some(Kind::Parameter { declaration, index });
            }
            match &frame.sees {
                #[cfg(any(feature = "php", feature = "rust"))]
                Sees::Nothing => return None,
                Sees::Everything => {}
                #[cfg(feature = "php")]
                Sees::Only(names) if names.iter().any(|seen| seen == name) => {}
                #[cfg(feature = "php")]
                Sees::Only(_) => return None,
            }
        }
        None
    }
}

#[cfg(all(test, feature = "php"))]
mod tests {
    use super::*;

    /// The parameter at `index` of the function at `declaration`, as
    /// [`Scopes::parameter`] answers it.
    fn parameter(declaration: usize, index: usize) -> Kind {
        Kind::Parameter { declaration, index }
    }

    #[test]
    #[cfg(feature = "script")]
    fn a_name_is_the_parameter_of_the_closest_frame_that_declares_it() {
        let mut scopes = Scopes::default();
        assert_eq!(scopes.parameter("a"), None);
        scopes.declare("a", Some(0));
        scopes.hoist("a");
        assert_eq!(scopes.parameter("a"), None);
        scopes.function(Some(3), Sees::Nothing);
        scopes.declare("a", Some(0));
        scopes.declare("b", Some(1));
        scopes.declare("a", None);
        scopes.function(Some(4), Sees::Everything);
        scopes.declare("c", Some(0));
        scopes.block();
        scopes.declare("b", None);
        assert_eq!(scopes.parameter("a"), Some(parameter(3, 0)));
        assert_eq!(scopes.parameter("b"), None);
        assert_eq!(scopes.parameter("c"), Some(parameter(4, 0)));
        scopes.leave();
        assert_eq!(scopes.parameter("b"), Some(parameter(3, 1)));
        scopes.hoist("c");
        scopes.hoist("d");
        assert_eq!(scopes.parameter("c"), Some(parameter(4, 0)));
        scopes.function(Some(5), Sees::Everything);
        scopes.block();
        scopes.hoist("a");
        assert_eq!(scopes.parameter("a"), None);
        scopes.leave();
        scopes.leave();
        assert_eq!(scopes.parameter("d"), None);
    }

    #[test]
    #[cfg(feature = "rust")]
    fn a_shadow_hides_a_parameter_from_where_it_is_declared() {
        let mut scopes = Scopes::default();
        scopes.shadow("a");
        scopes.function(Some(0), Sees::Nothing);
        scopes.declare("a", Some(0));
        assert_eq!(scopes.parameter("a"), Some(parameter(0, 0)));
        scopes.shadow("a");
        assert_eq!(scopes.parameter("a"), None);
    }

    #[test]
    fn a_function_sees_what_it_says_it_sees() {
        let mut scopes = Scopes::default();
        scopes.function(Some(0), Sees::Nothing);
        scopes.declare("a", Some(0));
        scopes.declare("b", Some(1));
        scopes.function(Some(1), Sees::Only(vec!["a".to_owned()]));
        assert_eq!(scopes.parameter("a"), Some(parameter(0, 0)));
        assert_eq!(scopes.parameter("b"), None);
        scopes.function(Some(2), Sees::Nothing);
        assert_eq!(scopes.parameter("a"), None);
        scopes.leave();
        scopes.leave();
        scopes.function(Some(3), Sees::Everything);
        assert_eq!(scopes.parameter("b"), Some(parameter(0, 1)));
    }
}
